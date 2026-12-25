## Module Map
- `mod.rs` — Bot entrypoint, multi-tick gunfire `hear()` accumulator & tick scheduler (`Competitor`, `EvolvableBot`, `CompetitorBot::think_observation`).
- `genes.rs` — 8 evolved strategic parameters (`Params`, `GENES`).
- `genome.json` — Shipped evolved genome values (written only by `rts-arena evolve`).
- `orders.rs` — Command builders, post-admission commits & 80-APM budgeter (`PrioritizedCmd`, `CommitAction`, `admit_and_commit_prioritized`).
- `memory.rs` — FoW state, `96t` shroud cannon tracker (`recent_shell_shooters`), `last_armor_clash_tick` & 2nd-Factory/bunker tracking (`TacticalMemory::refresh`).
- `wave.rs` — 2v2 team-synced wave gating, Derrick-scaled FoW boom/rebuild estimator & early `25%`-loss regroup (`refresh_wave_controller`, `check_wave_regroup`).
- `placement.rs` — Build-order choice & threat-away 4-pass site resolver (`TechFocus`, `desired_next_building`, `find_build_site_with_fallback`).
- `planner.rs` — Unit queue scheduler, compact 2v2 Infantry screen, Tank reserve priority & anti-mass-bazooka rifle scaling (`plan_production`, `queue_heavy_vehicles`).
- `recon.rs` — FoW geometry, shroud cannon response, own-half Derrick frontier & team closeout targeting (`pick_exploration_target`, `pick_ground_combat_target`).
- `engineers.rs` — Survival retreat, 1-per-Derrick pre-T2 fanout, uninterrupted Derrick captures, scrap eco & Field Tank Medic (`micro_engineers`, `try_assign_scrap_or_derrick`).
- `infantry.rs` — Forest/Crops `HoldFire` spotters, expected-Derrick scout hold, Fortify/Garrison & AA screen (`micro_infantry`, `micro_line_infantry_unit`).
- `tanks.rs` — Rear-armor-safe `<42.5t` front hold, shroud-aware dock/kite, closeout Factory sniping & LOF sidestep (`micro_tanks`, `try_tank_fire_or_siege`).
- `march.rs` — Contested-only bridge flanking, vanguard/ally cohesion pacing, `40.5..46.5t` standoff concaves & direct pullback (`march_attack_tanks`, `march_staging_tanks`).
- `air.rs` — Helipad dock/reload, 16-angle AA-safe standoff hover & AWACS spotting (`micro_helicopters`, `pick_safe_heli_hover`).
- `support.rs` — Off-map `ArtilleryCall` (`8t` splash), retreat-only `SmokeCall` & `TacticalMicro` 2v2 `MapPing` sync (`micro_support_abilities`, `try_call_smoke`).
- `thoughts.rs` — In-character strategy narration (`Mind::reflect`, `LINES`; reads state only).

## Round 14 Changes (`ARENA_ROUND=14`, 80 APM, 0 drops)
1. **Compact 2v2 Infantry Screen, Uninterrupted Tank Queue & Pre-T2 Derrick Fanout (`genes.rs`, `planner.rs`, `engineers.rs`, `infantry.rs`):**
   - Reset `infantry_screen_cap` default `8 -> 7` (`5..=10`, overriding evolved `14`) with a 2v2 `-1` team discount (`12` team Infantry vs `28` in R13), kept `340 cr` Tank reserve once `4-5` spotters exist, and added dynamic rifle scaling (`<= 15`) only against mass enemy Infantry (`>= 14`).
   - Spread pre-T2 Engineers `1`-per-Derrick across own-half frontiers without aborting active captures for early Factory recall, and held cross-map `observer_id` until expected own-half Derricks are found.
2. **Stopping 2v2 t=600-900s Collapses & 1v1 Scrap-Trap Dives (`wave.rs`, `memory.rs`, `march.rs`, `tanks.rs`, `support.rs`, `orders.rs`, `recon.rs`):**
   - Tracked unseen shroud `TankShell` shooters across `4.8s` (`96` ticks) in `recent_shell_shooters` so `check_wave_regroup`, Tank docking/kiting, and `pick_ground_combat_target` account for hidden `30..64t` enemy cannons.
   - Synchronized 2v2 wave launches on combined team power, added Derrick-scaled FoW boom/lull rebuild floors (`last_armor_clash_tick`) to avoid premature `18`-Tank dives into `opus_med`'s base scrap trap, and promoted `MapPing` to `TacticalMicro`.
   - Stopped rear-armor (`1.65x`) retreat/kite slaughters: disabled uncontested bridge splitting, paced vanguard/ally column cohesion, held `40.5..46.5t` firing concaves, blocked `<42.5t` wounded spin-kiting and winning-fight `bloodied_turn` retreats, and restricted `SmokeCall` strictly to active retreats and critical building defense (fixing mid-attack self-blinding that dropped 1v1 `UrbanDesert` from `17.8%` to `44.0%`).

## Round 14 Benchmarks (`--suite mini` 64g & `check` 64g, 0 APM drops)
- **2v2 vs `hof:prev2` (`hof_r12_carbon`):** **`40.6%`** (`4-20-40`, `-65.8` Elo, Tanks `56.6` vs `61.2`, Scrap `2,003` vs `2,928`) -> **`59.2%`** (`18-10-36`, `64.3%` Decisive WR, Edge **`24-9`**, **`+64.3` Elo / `+130.1` gain**; Tanks **`67.6` vs `62.3`**, Scrap **`3,450` vs `2,456`**, End Army **`8,077` vs `4,859`**; `Alpine 67.0%`, `Farmland 57.7%`, `Urban 52.6%`).
- **2v2 vs `hof:prev1` (`hof_r13_opus`):** **`53.1%`** (`2-5-57`, Edge **`34-14`**, **`+21.5` Elo**; Tanks `73.8` vs `69.1`, Scrap **`4,281` vs `3,244`**, End Army **`8,486` vs `5,439`**).
- **1v1 vs `hof:prev1` (`hof_r13_opus`, `mini`):** **`33.1%`** (`9-30-25`, `-122.4` Elo, Scrap `1,828` vs `3,091`) -> **`46.4%`** (`10-17-37`, Edge **`18-13`**, `-25.1` Elo / **`+97.3` gain**; Tanks **`42.1` vs `40.0`**, Scrap **`2,678` vs `2,578`**; `Farmland 21.9% -> 49.1%`).
- **1v1 `check` (`hof:prev1` + `bot:opus_med`, 2x32g):** **`54.1%`** (`6-6-20`, Edge **`12-6`**, **`+28.6` Elo**; Scrap **`3,219` vs `2,150`**).

## Hypotheses for Round 15
1. **2v2 Timeout Breaker via Coordinated `ArtilleryCall` + 2nd Factory (`support.rs`, `planner.rs`):** 57/64 2v2 games vs `hof:prev1` timed out despite a `34-14` edge and `8,486 vs 5,439` End Army; banking synchronized double-Artillery + 2nd Factory once `team_tanks >= 32` should convert 2v2 army leads into base eliminations.
2. **Mid-Late AWACS Helicopter Spotter (`placement.rs`, `air.rs`):** Adding 1 `39t`-vision Helicopter hovering at `34t` AA-safe standoff once `tank_count >= 18` should let `54t` Tank cannons fire first on `UrbanDesert` hills without losing ground spotters.
3. **Aggressive Midline Scrap Denial Escorts (`engineers.rs`, `tanks.rs`):** Pairing 2 dedicated field Engineers `18t` behind the post-battle Tank line should push 1v1 scrap recovery past `3,500 cr`.
