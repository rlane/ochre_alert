## Module Map
- `mod.rs` — Bot entrypoint, multi-tick gunfire `hear()` accumulator & tick scheduler (`Competitor`, `EvolvableBot`, `CompetitorBot::think_observation`).
- `genes.rs` — 10 strategic parameters (`wave_min_tanks=10`, `wave_power_lead=9`, `retreat_power_ratio=1.02`, `wave_keep_frac=0.60`, `regroup_ticks=240`, `midfield_hold_frac=0.18`, `combat_dock_hp=0.56`, `infantry_screen_cap=8`, `wounded_kite_hp=0.52`, `field_engineer_cap=4`).
- `genome.json` — Shipped evolved genome values (written only by `rts-arena evolve`).
- `orders.rs` — Command builders (with `scrap_id=0` area-reclaim `CollectScrap`), post-admission commits & 80-APM budgeter (`PrioritizedCmd`, `CommitAction`, `admit_and_commit_prioritized`).
- `memory.rs` — FoW state, 10s `recent_shell_shooters` retention, synchronized 2v2 `refresh_staging_pullback`, and `+3`-Tank-lead flank Derrick raids (`TacticalMemory::refresh`, `refresh_staging_pullback`, `refresh_derrick_raid`).
- `wave.rs` — Unseen Tank production estimator, false-retreat-proof `unseen_ambush` check, and post-clash `+3`/`+4`-lead tempo pushes (`refresh_wave_controller`, `estimate_unseen_enemy_tanks`, `check_wave_regroup`).
- `placement.rs` — 2nd-Factory-before-Helipad tech order & threat-away polar-ring site resolver (`TechFocus`, `desired_next_building`, `find_build_site_with_fallback`).
- `planner.rs` — Unblocked `$850` Artillery / `$250` Smoke reserves, `6-7` Infantry anti-spotter/Bazooka screen floor in armor wars, and continuous Tank/Engineer pipeline (`plan_production`, `queue_heavy_vehicles`, `queue_barracks_units`).
- `recon.rs` — Live `48t` high-ground `cannon_range_at`, `54.5t` cannon-safe `outnumbered_mid` pullback (against both visible and shroud Tanks), and `46.5t` staging standoff (`pick_defensive_or_staging_target`, `pick_ground_combat_target`).
- `engineers.rs` — `38t` Tank-screened area scrap salvage, shadow-escorted flank Derrick raid Engineers, and Field Tank Medic (`micro_engineers`, `try_assign_scrap_or_derrick`, `try_dispatch_raid_engineer`).
- `infantry.rs` — Non-oscillating `HoldFire` stealth spotters (`crate::geo::find_nearest_stealth_cover` >= `18.5t` from enemy armor), anti-spy forest sentry, and `31t`-Bazooka screen (`micro_infantry`, `compute_spotter_destination`).
- `tanks.rs` — `<=12t` front-armor reverse on both `regroup` and `staging_pullback`, LOF-aware target selection + `12t`-cooldown sidestep, and `>=49t` Factory docking (`micro_tanks`, `try_tank_survival_and_maneuver`, `try_tank_fire_or_siege`).
- `march.rs` — Visible-only `overwhelming_push` gate, `8+`-Tank `0.92 rad` 1v1 flank wing, and `16.5t` 2v2 wing concaves (`march_attack_tanks`, `march_staging_tanks`).
- `air.rs` — Helipad dock/reload, `27.2t`/`21.6t` rocket/gun standoff hover outside `31t` AA Bazookas & AWACS spotting (`micro_helicopters`, `pick_safe_heli_hover`).
- `support.rs` — `$250` offensive pincer/shroud-ambush & retreat `SmokeCall`, `$850` `ArtilleryCall` & 2v2 `MapPing` (`micro_support_abilities`, `try_call_artillery`, `try_call_smoke`).
- `thoughts.rs` — Price-agnostic oil-baron strategy narration (`Mind::reflect`, `LINES`; reads state only).

## Round 27 Changes (`ARENA_ROUND=27`, 80 APM, `--max-mins 25`, `hof:prev1` / `hof:boss` = R26 `neon_high`)
1. **Midgame (`t=300s-450s`) Tank Survival, Synchronized Pullback & False-Retreat Fix (`wave.rs`, `memory.rs`, `recon.rs`, `tanks.rs`, `infantry.rs`, `planner.rs`):**
   - **Diagnosed 7 free 1v1 & 2v2 traces vs `hof:prev1` (`hof_r26_neon`) & `hof:boss`:**
     - (a) `wave.rs` `unseen_ambush` triggered `bloodied_turn` retreats whenever `hit_tanks >= 2` regardless of power advantage (e.g. retreating from a `36.2 vs 10.2` winning fight in `2v2#101`, exposing rear armor and leaving scrap). Fixed `unseen_ambush` to require `(vis_et_cnt == 0 && shroud_et_cnt >= 2) || enemy_pwr >= fwd_pwr * 0.88`.
     - (b) In `recon.rs` & `memory.rs`, `outnumbered_mid` only stepped `54t` back when `vis_et == 0` and waited for a `+3` Tank deficit in 2v2 before triggering `staging_pullback`, leaving `8 vs 10` staging Tanks inside `41t` of `neon_high`'s spotter-fed gun line while `tanks.rs` only used `<=12t` reverse during `regroup_until_tick` (pivoting `1.65x` rear armor on `staging_pullback`). Fixed `outnumbered_mid` to step `>=54.5t` away from visible and shroud Tanks, tightened `refresh_staging_pullback` + 2v2 `Repair` ping sync, and extended `<=12t` front-armor reverse (`9.4t`) to `staging_pullback`.
     - (c) Stopped spotter `HoldFire` oscillation (`HF=239 -> ~12`, saving ~18 APM and preserving stealth), used `crate::geo::find_nearest_stealth_cover` outside `18.5t` of enemy Tanks, added `+24.0` LOF-blocked target scoring penalty + `12`-tick sidestep cooldown, and raised armor-war Infantry pipe floor to `6-7` so waves never march `0I/11T`.
2. **Immediate `+3` Lead Conversion (Tempo Waves, Flank Wing & Derrick Steals) + Area Scrap Salvage (`wave.rs`, `march.rs`, `memory.rs`, `engineers.rs`, `orders.rs`):**
   - Added pure-armor post-clash `lead_press_1v1` (`8+` Tanks, `+3` Tank lead) & `lead_press_2v2` (`12+` team Tanks, `+4` lead) plus `1v1` `momentum_press` (previously omitted from the 1v1 branch), lowered 1v1 flank wing split to `8+` Tanks (`0.62/0.30 rad`), unlocked non-air `+3`-lead Derrick steals at `7` (1v1) / `5` (2v2) Tanks with shadow-escorting Engineers, and switched `CollectScrap` to `scrap_id = 0` area-reclaim with `38t` 1-Tank screening.
   - **Tested & reverted two worse variants via paired `ab`:** `>90 deg` 6-Tank/2v2 `flank_waypoint` splits + un-gated 7-Tank `lead_press_1v1` isolated small wings against `hof_r23_opus` (`51.9% -> 30.1%`) and `urban_skirmish#105` (`55.6% -> 36.2%`); removing `hit_tanks >= 2` from `unanswered_spotter` dropped 1v1 `15.0% -> 6.2%`. Reverted both.

## Round 27 Benchmarks (`ARENA_ROUND=27`, 320/512 eval games used, 0 warnings, 0 Rejected cmds)
- **Micro-Scenario Drills vs `hof:prev1`:** Mean combat drill score **`53.1% -> 54.8%`** (`urban_skirmish#105` `56.6%/41.5% -> 65.2%/50.7%`).
- **Paired `ab` vs `hof:prev1` (`hof_r26_neon`, `32g screen`, 1v1+2v2):** **`18.0% -> 30.6%` (`+12.6% +/- 10.1%`, `z=+1.25`, `wins +5`)** — **`2v2` `23.1% -> 46.3%` (`+23.2%`, `z=+1.34`, `wins +4`)**, **`1v1` `12.9% -> 15.0%` (`+2.1%`, `wins +1`)**.
- **Paired `ab` vs `hof:boss` (`+20%` income) & `hof:prev2` (`64g screen`, 1v1+2v2):** **`1v1 vs hof:boss` `4.7% -> 12.5%` (`+7.8%`, `wins +2`)**, overall `wins +2` (`z=-0.58`, within noise).

## Hypotheses for Round 28
1. **Chokepoint Back-Row Concave Fanning (`tanks.rs`, `march.rs`):** In narrow bridge/hill engagements (`tank_concave#109 swp=false`, `LOF=59.8%`), shifting back-row Tanks onto a second concentric `46.5t` arc offset by half-slot angles should unlock simultaneous 2-rank volleys without crowding the front row into `31t` Bazookas.
2. **Pre-Contact Coordinated Artillery on Enemy Spotter Cover (`support.rs`, `planner.rs`):** When `shroud_et >= 2` shells our line from behind forest/urban cover between `t=300s-450s`, calling `$850` Artillery on the dense stationary gun cluster (`live_shooters >= 3`) at `6+` Tanks instead of `8+` should break `neon_high`'s static ambush concaves.
3. **Helicopter Back-Corner Derrick Drop vs `hof:boss` (`air.rs`, `engineers.rs`):** Airlifting 1 Engineer + 2 Bazookas via a late Helipad onto rear `hof:boss` Derricks can swing `+4.0..+5.0` cr/s (`+$250` bounty) without splitting front-line armor.
