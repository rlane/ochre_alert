## Module Map
- `mod.rs` — Bot entrypoint, plan selection (`plans`, `follow_plan`), gunfire `hear()` accumulator & tick scheduler (`Competitor`, `EvolvableBot`, `CompetitorBot::think_observation`).
- `plans.rs` — Three distinct game plans (`Playbook::{Ledger, Foreclose, Skybaron}`, `PLANS`, `Playbook::from_index`, `Playbook::thought_tag`).
- `genes.rs` — 10 evolved parameters for `Ledger` & shared micro (`wave_min_tanks`, `wave_power_lead`, `retreat_power_ratio`, `wave_keep_frac`, `regroup_ticks`, `midfield_hold_frac`, `combat_dock_hp`, `infantry_screen_cap`, `wounded_kite_hp`, `field_engineer_cap`).
- `genome.json` — Shipped evolved genome values (written only by `rts-arena evolve`).
- `orders.rs` — Command builders (including `LoadTransport`, `UnloadTransport`, area-reclaim `CollectScrap`) & 80-APM budgeter (`PrioritizedCmd`, `CommitAction`, `admit_and_commit_prioritized`).
- `memory.rs` — FoW state, plan state (`playbook`, `foreclose_flank`, `skybaron_helis_minted`, `airlift`), pre-T2 rush recall, and 2nd-Factory latch (`TacticalMemory::refresh`).
- `wave.rs` — Unseen Tank estimator, regroup controller (with `Foreclose` flank-flip resets), and plan-specific wave launch dispatch (`refresh_wave_controller`, `check_wave_regroup`).
- `placement.rs` — Tech order (`Skybaron` Helipad-first vs Factory-first) & threat-away polar-ring site resolver (`TechFocus`, `desired_next_building`, `find_build_site_with_fallback`).
- `planner.rs` — Plan-aware macro production, tech/ability credit reserves, `Foreclose` combined-arms raider stream, and `Skybaron` 2-gunship Factory latch (`plan_production`, `queue_heavy_vehicles`, `queue_barracks_units`).
- `recon.rs` — High-ground `cannon_range_at`, `54.5t` staging standoff, and `Foreclose` target delegation (`pick_ground_combat_target`, `pick_exploration_target`).
- `engineers.rs` — `1400 cr` Helipad vs `2200 cr` Factory builder recall, airlift boarding lock, area scrap salvage, raid Engineer dispatch, and Field Tank Medic (`micro_engineers`).
- `infantry.rs` — `HoldFire` stealth spotters, airlift boarding lock, anti-spy sentry, and `31t` Bazooka screen (`micro_infantry`, `compute_spotter_destination`).
- `tanks.rs` — `<=12t` front-armor reverse on `regroup` & `staging_pullback`, LOF-aware target selection + sidestep, and `>=49t` Factory docking (`micro_tanks`).
- `march.rs` — Multi-bridge flanking, unthrottled `Foreclose` wolfpack pace, `8+`-Tank 1v1 flank wing, and `16.5t` 2v2 wing concaves (`march_attack_tanks`, `march_staging_tanks`).
- `air.rs` — Shared Helipad dock/reload, `32.5t` AA counter, and 16-angle AA-safe hover scorer (`micro_helicopters`, `try_reload_or_dock_heli`, `pick_safe_heli_hover`).
- `foreclose.rs` — `Playbook::Foreclose`: 8-Infantry outer-flank bailiff squad, immediate first-Tanks outer-rim (`1.04 rad`) Derrick/Engineer wolfpack, flank flipping, and trailing raider Engineer (`should_launch_wolfpack`, `pick_foreclose_target`, `staging_flank_outpost`).
- `skybaron.rs` — `Playbook::Skybaron`: Helipad-before-Factory build order, zero-AA gunship raids, `LoadTransport`/`UnloadTransport` air-cavalry Derrick drops, and `39t`-spotted `48t` Tank pushes (`desired_building`, `micro_skybaron_helis`, `should_launch_wave`).
- `support.rs` — Early `2+`-Tank `Foreclose` offensive/retreat `SmokeCall`, `$850` `ArtilleryCall` & 2v2 `MapPing` (`micro_support_abilities`, `try_call_artillery`, `try_call_smoke`).
- `thoughts.rs` — Oil-baron plan announcements (`plan_ledger`, `plan_foreclose`, `plan_skybaron`) & key-moment narration (`bailiff_march`, `flank_pivot`, `airlift_drop`, `gunship_wing`).

## Round 28 Game Plans (`ARENA_ROUND=28`, 3 of 3 Distinct Plans Verified)
1. **`ledger` (Unchanged Round 27 First Plan — 100% identical orders):**
   - *First 5 min:* Barracks (`25s`), 2–3 Engineers, 3 Infantry, 1st Factory (`~3:15` avg under rush mix, `~2:41` clean), hidden `HoldFire` spotters holding own midfield (`0%` Helis, `~7:30` first attack).
   - *How it wins:* Out-trades `t=300–450s` armor clashes via `48t` spotter-fed cannon concaves, `<=12t` front-armor reverse, 2nd Factory scaling, and `$850` Artillery.
   - *What beats it:* `+20%` passive-income scaling (`hof:boss`) or multi-angle Derrick steals while it waits for `7` (1v1) / `16` (2v2) Tanks at home midfield.
   - *Score (`suite screen`, 1v1+2v2, 64g/pair):* **`20.3%`** vs `hof_r27_neon` (`16.2%`) & `neon_high` (`24.5%`); **`24.1%`** vs `hof_r23_opus` (`48.1%`) & `hof_boss` (`0.0%`).
2. **`foreclose` (Outer-Flank Bailiff Storm & First-Tanks Wolfpack Hunt):**
   - *First 5 min:* Barracks (`25s`), 8 Raider Infantry + trailing Raider Engineer cross into the enemy's outer flank by `~2:15–3:00` (`53%` Infantry share at `5:00`, `30%` off-center, automatically recalling if rushed pre-T2), followed by Factory (`~3:35`) whose **first 1–2+ Tanks leave at once** along `1.04 rad` outer corridors with `$250` Smoke to hunt Engineers and outer Derricks, flipping flanks on stiff resistance and latching an early 2nd Factory.
   - *How it wins:* Breaks exposed openings, steals outer Derricks (`+$250` + `+4/+5 cr/s`), screens Wolfpack Tanks with fortified `0.095x`-shell-damage Bazooka raiders, and converts `+2`/`+3` Tank leads directly into flank base sieges.
   - *What beats it:* Heavy air superiority (`3+` Gunships outside `31t` Bazooka reach) or fortified outer-flank traps before Wolfpack armor arrives.
   - *Score (`suite screen`, 1v1+2v2, 64g/pair):* **`34.5%`** vs `hof_r27_neon` (**`41.6%`**) & `neon_high` (`27.5%`); **`42.9%`** vs `hof_r23_opus` (**`61.0%`**) & `hof_boss` (**`24.8%`**). Lookalike vs `ledger`: `1.0 / 1.2 / 6.1 / 1.6` (all 4 aspects noticeable).
3. **`skybaron` (Helipad-First Gunships & Air-Cavalry Derrick Drops):**
   - *First 5 min:* Barracks (`25s`, 3 Engineers + anti-rush Infantry scaling), **Helipad first (`~1:52–2:05`)** before Factory (`~5:00–5:29`), `54–62%` Helicopter share at `5:00`; 2+ Gunships hunt enemy Engineers, unscreened Tanks, and Derricks outside `32.5t` AA arcs while airlifting (`LoadTransport`/`UnloadTransport`) an Engineer + Infantry onto distant unguarded Derricks, latching Factory #1 after 2 minted/queued Helis.
   - *How it wins:* Punishes Factory-first openings (Tanks lack AA), captures cross-terrain oil by air, and pairs `39t`-vision aerial spotters (`36.4t` AA-safe hover) with `48t` Tank cannons that outrange `31t` enemy AA Bazookas by `17t`.
   - *What beats it:* Early spread Bazooka garrisons (`+10–20%` building reach) combined with rival air-superiority packs contesting Helipad reloads.
   - *Score (`suite screen`, 1v1+2v2, 64g/pair):* **`32.1%`** vs `hof_r27_neon` (**`34.6%`**) & `neon_high` (**`29.5%`**); **`27.6%`** vs `hof_r23_opus` (`28.9%`) & `hof_boss` (**`26.2%`**). Lookalike vs `ledger`: `5.7 / 3.4 / 3.3 / 0.3` (3 aspects noticeable).

## Unbuilt Candidate Plans & Hypotheses for Round 29
1. **Unbuilt Plan — `monopoly` (5-Engineer Guarded Oil Boom & Fast Dual-Factory Artillery Juggernaut):** Open Barracks -> 5 early Engineers double-capturing mid/flank Derricks in `14s` behind 8 fortified Derrick-guard Infantry, delaying 1st Factory (`~190s`) to rush an immediate **2nd Factory (`~265s`)** before attacking with `8` Tanks/min + `$850` Artillery. Deferred because early first-attack timing and `0%`-Heli army mix overlap `ledger` more closely than `foreclose` and `skybaron`, and exposed Engineers risk early gunship/rush losses.
2. **Unbuilt Plan — `tollbooth` (Forward Urban Garrison Siege & Smoke-Artillery Lockdown):** March 10–12 early Infantry + 2 Combat Engineers to central Civilian buildings by `t=95s` (`+10–20%` garrison Bazooka reach + free internal repair), backed by siege Tanks and `$850` Artillery on stalled armor. Deferred due to open `farmland` map variance.
3. **Round 29 Hypothesis (`skybaron` vs `hof:prev2` Air Duel):** Add focus-fire rocket volley pairing and home-pad AA Bazooka ambush traps when `recent_enemy_helis >= 3` to lift `skybaron`'s `28.9%` air-mirror score toward `45%+`.
