## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `air::micro_air_pack` or `helis::micro_helis`
- `plans.rs` — `Playbook::{Ambush, Rush, Air}` and `PLANS` table (`ambush` default Tank line, `rush` opening Infantry storm, `air` early-Helipad gunship wing)
- `rush.rs` — infantry rush waves (`micro_rush`) with one-way `Rush::finished` latch and home-hold during `rush_defense_active`
- `air.rs` — early-Helipad Air Cavalry (`desired_air_building`, `air_credit_reserve`, `plan_air_production`, `micro_air_pack`): unified 1v1/2v2 Barracks -> 8 Infantry -> Helipad -> Gunships + Factory opening with rush cancel/pivot (`rush_occurred`) and midgame Barracks rebuild
- `genes.rs` — 12-gene `Params` table (`genes!` macro) used by `ambush` and shared combat modules
- `genome.json` — shipped evolved genome file (never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, precision `rush_defense_active`, `enemy_air_peak`, air/infantry-discounted FoW Tank estimator, battle ledger, `PincerAssault` launch triggers (`broken_wave_push`, `battle_won_push`, `late_decisive`, `max_army_push`)
- `macro_plan.rs` — 8-Inf (1v1) / 9-Inf (2v2) opening before Factory, shared `rush_inf_target`, `plan_post_factory_barracks`, midgame Barracks rebuild when destroyed, reactive Helipad
- `engineers.rs` — Factory & `air` Helipad pre-staging (1v1+2v2), Infantry-aware evasion, rush-clamped Derrick capture, safe scrap collection, field repair
- `infantry.rs` — opening recon (first 2 scouts + 3rd+ dug-in home defense squad across all plans), shared rush/pre-Tank defense dispatch, `HoldFire` stealth spotters, rear AA Bazooka umbrella behind Tanks
- `infantry_aa.rs` — shared fortified rush-defense concave (`opening_base_threat`, `micro_opening_base_defense`, tight 2.6t spacing, no opening house-splitting), AA Bazooka volley control (`micro_aa_bazookas`), Factory AA guard
- `tanks.rs` — Factory docking & short-range reverse, 38t BaseDefense standoff vs Infantry rushes, mass-infantry reverse, spotter/ratio-gated staging, fast LOF-blocked unsticking
- `tank_combat.rs` — wide-concave `FormationMove`, `issue_short_reverse`, Tank-first & damaged-production-locking `issue_focus_fire`, river-safe `PincerAssault`, Derrick raid squad
- `helis.rs` — reactive air-superiority Helicopter wing for `ambush`/`rush` with outnumbered fleet avoidance
- `support.rs` — counter-trench `ArtilleryCall` (`find_trench_artillery_target`), midgame Artillery, defensive Smoke, 2v2 `MapPing`
- `thoughts.rs` — live hype-man sports commentator persona (`plan_ambush`, `plan_rush`, `plan_air`, `air_raid`, `rush_defense` shifts)

## Round 31 Game Plans (new timeout scoring; R30 baseline marked)
1. **`ambush`** (R30 new rule: 48% [17% TO]; R30 threats: 3% `siege`, 3% `rush`, 8% `exp:gunship`; R31 10-Inf screen A/B vs threats: `8.9% -> 27.5%`, `+18.6%` [`1v1 rush 37.6%`, `2v2 rush 69.2%`, `1v1 siege 25.6%`, `2v2 siege 19.5%`]):
   - *Enemy sees (0–8 min):* Fast Factory, no early Helipad, late Tank pincer.
   - *Soldiers at 2:00:* 8 living Infantry in 1v1 (2 scouts + 6 dug-in home guards), 18 per team in 2v2.
   - *Final attack trigger:* `PincerAssault` launches on `strong_enough` (`>= 11` 1v1 / `20` 2v2 Tanks & ratio >= `strike_advantage`), `broken_wave_push` (after holding a rush with `seen_et == 0` & `>= 8/14` Tanks), `battle_won_push`, 2v2 ally Attack ping, `late_decisive` (`t >= 12:00`), or `max_army_push`; holds empty-base siege down to 3 healthy Tanks and locks focus fire onto damaged production buildings.
   - *What beats it:* Massed `exp:gunship` (6–8 Helis + Artillery) and sustained `+20%` income (`hof:boss`).
2. **`rush`** (R30 new rule: 52% [14% TO]; R30 threats: 7% `siege`, 22% `exp:gunship`; R31 `final-check` pre-fix 11.4% vs `hof:prev1`+`opus_med`):
   - *Enemy sees (0–8 min):* Barracks -> 16–18 Infantry (`12` Wave 1 at `~1:32`, `6+` Wave 2 right behind, `~78%` inf@5:00), immediate base storm at `~1:50–2:05`, late Factory (`~4:55`), no early Helipad.
   - *Soldiers at 2:00:* 12–18 Infantry (Wave 1 already hitting enemy base at `~2:08`; holds home if counter-rushed by a larger swarm).
   - *Final attack trigger:* Immediate 12-Infantry Wave 1 + 6-Infantry Wave 2 storm (`micro_rush`), followed by shared Tank `PincerAssault` triggers after `Rush::finished`.
   - *What beats it:* Larger early Infantry swarms (`opus_med#siege`) and massed `exp:gunship`.
3. **`air`** (R30 new rule: 41% worst plan [11% TO]; R30 threats: 4% `siege`, 9% `rush`, 26% `exp:gunship`; R31 `final-check` vs `hof:prev1`+`opus_med`: `20.0 ± 6.9%` [8/64 TO], `different` on 3 aspects `2.9/1.1/1.2`; R31 screen A/B vs threats: `11.6% -> 19.1%`, `+7.5% ± 5.2%`, `z=+1.46`, `11/96` TO [`2v2 rush 37.5%->75.3%`, `2v2 siege 0.2%->25.3%`, `1v1 rush 0.1%->12.5%`, `2v2 exp:gunship 31.2%->0.8%`]):
   - *Enemy sees (0–8 min):* Early Helipad (~2:00) before Factory, 2+ Gunships raiding flanks before 5:00, then Tanks + Gunships.
   - *Soldiers at 2:00:* 8 living Infantry in 1v1 (2 scouts + 6 dug-in home guards), 16–17 per team in 2v2 (teammate 0 now opens Barracks -> 8 Inf -> Helipad instead of 0-Barracks Helipad).
   - *Final attack trigger:* Continuous Gunship flank raids on Engineers/Derricks, followed by shared ground+air `PincerAssault` (`broken_wave_push` / `strong_enough` / `battle_won_push` / `late_decisive` / `max_army_push`).
   - *What beats it:* Dedicated mass-air `exp:gunship` (8 Helis + Artillery before we push) and fast 1v1 `rush` if Helipad cancels right at contact.

## Round 31 Changes & Verification (`ARENA_ROUND=31`)
- **2:00 soldier readiness in `air` (1v1 + 2v2) and `ambush` (`air.rs`, `macro_plan.rs`, `infantry.rs`, `infantry_aa.rs`, `engineers.rs`):** Unified 1v1 & 2v2 `air` onto Barracks -> 8 Infantry -> Helipad -> Factory (fixing 2v2 `air`'s 0-Barracks Helipad death at `t=360s` with 5 Infantry & 2946 cr unspent), raised `ambush` opening Infantry from `3` to `8` (1v1) / `9` (2v2), kept `idx >= 2` weapons-free and dug in together in front of our forward building across all plans, removed opening house-splitting garrisons (`2.6t` tight concave), and enabled midgame Barracks rebuild when destroyed. Net `-16` lines (`5,204` non-`thoughts.rs` lines, `296` headroom).
- **Match finishing & Heli safety (`state.rs`, `tank_combat.rs`, `helis.rs`):** Added `broken_wave_push` counter-strike trigger after holding an early rush, extended empty-base siege hold down to 3 healthy Tanks, boosted damaged-production focus-fire lock (`45 -> 75`), and blocked outnumbered Heli dives in `helis.rs`.
- **Reverted over-aggressive midgame tweaks:** Dropping spotters/watchers under air and adding a `ratio >= 1.02` `closing_push` regressed default `opus_med` A/B (`17.0% -> 8.3%`); reverting those and dialing opening Infantry `10 -> 8` swung default 64g A/B (`hof:prev1,bot:opus_med`) to **`17.0% -> 26.1%` (`+9.1% ± 6.4%`, `z=+1.41`, `+6` wins, Timeouts `12 -> 10`, Ahead `27.3% -> 34.6%`, 2v2 `+17.2%`)**.
- **Restored `rush` distinctiveness & punch (`macro_plan.rs`, `rush.rs`):** `final-check 1/2` showed `ambush` jumped to **`36.3%` (`50.0% ahead`)** and `air` was cleanly distinct (`20.0%`, `2.9/1.1/1.2` vs `ambush`), but `ambush` and old 12-Inf `rush` became lookalikes (`buildings 0.2`, `army 0.6`, `where 1.0`). Raised `rush` to a continuous 1-Barracks `12`+`6` wave storm (`18` Inf 1v1 / `16` Inf 2v2 before Factory), preserving the `~1:32` Wave 1 launch while separating `rush` from `ambush` on Factory timing, 5:00 army mix, attack time, and base pressure.
- **`test`:** 8/8 passed, **0 warnings**.

## Hypotheses for Round 32
1. **Beat `exp:gunship` with an early Tank+Bazooka timing push:** When `enemy_helipad_seen && seen_et <= 2` around `t=5:30–6:30`, push `exp:gunship`'s base with 6+ Tanks + 10+ Bazookas before it snowballs to 8 Helis + 8 Tanks + Artillery.
2. **Test `9` vs `8` opening Infantry in 1v1 `air`:** `10` Infantry gave `1v1 rush 32.1%` & `1v1 siege 12.5%` vs `8` Infantry's `12.5%` & `0.6%`; `9` in 1v1 `air` (keeping `8` in `ambush`) may capture most of the 1v1 rush/siege hold without hurting `gunline`.
3. **2v2 `air` vs `exp:gunship`:** Let teammate 0 build Helipad after `5` Infantry in 2v2 ONLY when teammate 1 is already anchoring `10` Infantry (15 team Inf at 2:00 + faster Helis vs `exp:gunship`).
