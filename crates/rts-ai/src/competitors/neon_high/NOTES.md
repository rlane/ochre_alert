## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; passes `tick` to `record_admitted`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) with Round 22 defaults (`hold_line_frac=0.50`, `strike_advantage=1.38`, `retreat_ratio=1.24`)
- `genome.json` — shipped evolved genome file (defaults override changed genes; never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, `enemy_air_active` air-threat memory, ground-only Tank `BaseDefense`, FoW-safe enemy estimator, empty-base `PincerAssault` closeout guard
- `macro_plan.rs` — `2I+2E+1I` / `2I+1E+1I` opening, real-rush Infantry defense (`opening_rush_raiders`), anti-blindness + air-reactive AA Infantry floor, zero-idle Tank upkeep reserve
- `engineers.rs` — 2-Engineer Factory pre-staging (`1720`/`1920 cr`), safe post-opening rebuild check, midpoint-safe scrap collection, bounded Derrick capture, field repair
- `infantry.rs` — wing-first opening recon, fearless `HoldFire` stealth spotters, flank/Derrick watchers, forward fortified Bazooka screen & urban garrisons
- `infantry_aa.rs` — dedicated AA Bazooka volley control (`micro_aa_bazookas`), 2-Infantry Factory AA guard (`assign_base_aa_guards`), pre-Factory opening rush defense (`micro_opening_base_defense`)
- `tanks.rs` — close-fire-safe Factory docking, contested-Derrick reserve intercept, dry-bank 2v2 ally-flank support, short-range reverse `Regroup`, standing Hammer wing
- `tank_combat.rs` — wide-concave `FormationMove`, Tank-first `issue_focus_fire` with high-priority enemy production destruction (`Factory > Helipad > Barracks`), `PincerAssault`, Derrick raid squad
- `support.rs` — midgame-reachable Artillery & defensive Smoke calls, 2v2 `MapPing` (`Attack`/`Defend`)
- `thoughts.rs` — live hype-man sports commentator persona (read-only state reflection)

## Round 23 Upgrades (Fortified AA Bazooka Doctrine, Base Closeout Focus, Opening Rush Defense)
Diagnosed Round 22's worst losses (`opus_med` 1v1 `33.4%` & 2v2 `25.8%`, `sonnet_high` 1v1 `fac1=none` opening rush losses, and rebuilt `opus_med`-based `exp:ambush` / `exp:flanker`):

1. **Fortified AA Bazooka Doctrine (`infantry_aa.rs`, `infantry.rs`, `macro_plan.rs`, `state.rs`):** Fixed the critical bug where `micro_combat_screen` classified `Helicopter` as `enemy_scout` — causing Infantry to walk unfortified toward Helicopters (unable to fire Bazookas!) while `HoldFire` spotters/watchers never shot air and `BaseDefense` pulled Tanks home against air targets they couldn't shoot. Now tracks `enemy_air_seen_tick` / `enemy_helipad_seen`, boosts AA Infantry cap (`+4`) & emergency floor (`5-6`, plus `1` non-air anti-blindness floor to prevent `0`-Infantry blindness like 2v2 `seed=114`), trims spotter/watcher slots under air threat, keeps 2 fortified AA Bazookas guarding our Factory, and immediately fortifies + focus-fires (`AttackEntity`) lowest-HP Helicopters within `31t`/`33.5t` (5 hits = 340 HP kill). Also restricts Tank `BaseDefense` to ground threats only.
2. **Production-Building Closeout Focus (`tank_combat.rs`, `state.rs`):** Raised non-Tank `issue_focus_fire` priority on enemy production buildings (`Factory 128`, `Helipad 122`, `Barracks 114` + damaged bonus) above enemy-garrisoned Civilian Buildings (`92+`) and stray Infantry (`62-97`), ordered `pick_pincer_target` `Factory > Helipad > Barracks`, and added `sieging_empty_base` so `PincerAssault` never aborts when actively shelling production buildings with `0` enemy Tanks nearby.
3. **Real Pre-Factory Rush Defense (`infantry_aa.rs`, `macro_plan.rs`, `state.rs`):** Fixed `sonnet_high` `fac1=none` losses where `building_credit_reserve` hoarded `2200 cr` while enemy Infantry killed our Barracks/Engineers. Now detects real rushes (damaged production building or `>= 2` raiders, ignoring lone passing scouts so 1v1 mirror Factory timing stays untouched), lifts the Factory reserve to train defending Infantry, and pulls opening scouts off `HoldFire` to clear the rush.
4. **Rejected Experiment:** Lowering `est_enemy_tanks` via air-spend discounts + early `lead_closeout` (`11T` vs `<=3T`) + letting buildings override `best_tank` in `issue_focus_fire` caused premature `PincerAssault`s into `opus_med`'s fortified defenses, crashing `1v1 vs opus_med` from `85.6%` to `26.4%` (`-59.2%`) and hurting `1v1 vs hof:prev1` (`-18.8%`). Reverted immediately.

## Round 23 Verification (Paired A/B `--suite screen` vs Round 22 baseline)
- **vs `opus_med` (32g):** `1v1` **`33.4% -> 85.6%`** (`+52.2% +/- 11.9%`, `z=+4.37`, `+8` wins); `2v2` **`25.8% -> 59.9%`** (`+34.1% +/- 9.2%`, `z=+3.69`, `+3` wins).
- **vs rebuilt `exp:ambush` + `exp:flanker` (64g):** **`35.2% -> 65.9%`** (`+30.7% +/- 6.1%`, `z=+5.00`, `+18` wins; 1v1 `exp:ambush 50.0% -> 81.2%`, `exp:flanker 20.4% -> 66.6%`; 2v2 `exp:ambush 41.5% -> 69.7%`, `exp:flanker 28.8% -> 46.1%`).
- **vs `sonnet_high` (16g 1v1):** **`59.5% -> 68.8%`** (`+9.3%`, `+2` wins; zero `fac1=none` deaths).
- **vs `hof:prev1` + `hof:boss` (64g):** `2v2 vs hof:prev1` **`50.0% -> 68.8%`** (`+18.8%`, `+3` wins); overall `32.8% -> 30.7%` (`-2.1%`, `z=-0.30`).

## Next Hypotheses (Round 24)
1. **Beat `hof:boss` (`hof_r22_neon` +20% income) via Earlier Midgame Derrick Steals & Anti-Spotter Sweeps:** Mirror frontal Tank fights lose to `+20%` income (`10-12%`); trace `hof:boss` games to test earlier 2-Tank + 1-Eng flank Derrick raids (`raid_min_tanks` 5-6) and active combat-Infantry Forest/Crop sweeps to blind the boss's Tank line.
2. **2v2 `exp:flanker` (`46.1%`) & `alpine_village` Closeout:** Trace remaining 2v2 losses vs `opus_med` and `exp:flanker` to ensure AA Bazookas advance alongside Tanks during deep `PincerAssault`s rather than lagging behind river chokes.
3. **Artillery Dodge vs `spy_in_place`:** When stationary Tanks sit unengaged for `> 15s` near enemy-held Forest/Crops, nudge the concave 8-10t laterally or send 1 combat Infantry to sweep nearby cover so enemy Artillery misses.
