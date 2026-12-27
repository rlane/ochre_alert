## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `air::micro_air_pack` or `helis::micro_helis`
- `plans.rs` — `Playbook::{Ambush, Rush, Air}` and `PLANS` table (`ambush` unchanged default, `rush` opens with infantry storm, `air` independent early-Helipad gunship wing)
- `rush.rs` — infantry rush waves (`micro_rush`) with one-way `Rush::finished` latch so late-game Tank dips never steal screening/AA infantry
- `air.rs` — reworked early-Helipad Air Cavalry (`desired_air_building`, `air_credit_reserve`, `plan_air_production`, `micro_air_pack`): 1v1 Barracks->Fast Helipad (~2:02)->2 Helis+4-5 Bazookas->Factory->Tanks+Helis; 2v2 Air-Lead Helipad (0:23)->Direct Factory->Gunships paired with Fast-Factory Tank partner
- `genes.rs` — 12-gene `Params` table (`genes!` macro) used by `ambush` and shared combat modules
- `genome.json` — shipped evolved genome file (never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, `air_helis_queued` monotonic counter, `enemy_air_active` & `enemy_inf_heavy` memory, air-discounted FoW Tank estimator, battle ledger
- `macro_plan.rs` — `2I+2E+1I` / `2I+1E+1I` opening, dispatches `Playbook::Air` (except 2v2 Tank anchor partner) to `air.rs`, rush Infantry cap, unfinished-Factory reserve, reactive Helipad
- `engineers.rs` — Factory & 1v1-`air` Helipad pre-staging, Infantry-aware 21.5t evasion toward home, midpoint-safe & mode-clamped Derrick capture, safe scrap collection, field repair
- `infantry.rs` — opening recon, pre-Tank base defense, defensive `0.32` anchor for 1v1 `air` pre-Tanks, `HoldFire` stealth spotters, flank/Derrick watchers, Bazooka screen & urban garrisons
- `infantry_aa.rs` — AA Bazooka volley control (`micro_aa_bazookas`), Factory AA guard, pre-Tank base threat detector (`opening_base_threat`)
- `tanks.rs` — Factory docking & short-range reverse, contested-Derrick intercept, spotter/ratio-gated staging, unseen-shell reverse, fast LOF-blocked unsticking
- `tank_combat.rs` — wide-concave `FormationMove`, `issue_short_reverse`, Tank-first `issue_focus_fire`, river-safe `PincerAssault`, Derrick raid squad
- `helis.rs` — reactive air-superiority Helicopter wing for `ambush`/`rush`
- `support.rs` — midgame Artillery, trade-loss defensive Smoke calls, 2v2 `MapPing`
- `thoughts.rs` — live hype-man sports commentator persona (`plan_ambush`, `plan_rush`, `plan_air`, `air_raid` shifts)

## Round 28 Game Plans (Scores on 64g `plans --mode both --suite screen` vs `hof:prev1` + `carbon_med`)
1. **`ambush` — `66.9 ± 3.9%`** (`50.0%` vs `hof:prev1`, `83.8%` vs `carbon_med`; **100% unchanged** from R27):
   - *Enemy sees (0–5 min):* Barracks -> 2-3 Eng + 3 scouts -> Fast Factory (`2:40`), no Helipad, `23%` inf, late first attack (`7:19`).
   - *How it wins:* Hidden `HoldFire` stealth spotters feed 48t Tank concaves, Factory docking repair, surgical Derrick raids, and late Anvil+Hammer `PincerAssault`.
   - *What beats it:* Early pre-Tank infantry rushes (`rush` 96.9%), fast Helipad + urban ambush (`hof:prev2`), and `+20%` income (`hof:boss`).
2. **`rush` — `90.1 ± 4.0%`** (`96.9%` vs `hof:prev1`, `83.3%` vs `carbon_med`; 1v1 `70.7%` vs `exp:flanker`, `54.0%` vs `hof:prev2`):
   - *Enemy sees (0–5 min):* Barracks -> 12 Infantry (`64%` inf@5:00), immediate base storm at `1:48` (`44%` at base), late Factory (`5:00`), no Helipad.
   - *How it wins:* Overwhelms Factory-first openings before Tanks exist, killing Engineers/buildings, then transitions cleanly into Tanks (`Rush::finished` latch prevents late-game re-rush stealing AA/spotters).
   - *What beats it:* Early fortified Bazooka walls + fast Helipad (`hof:prev2` on open `alpine_village` 26.6%).
3. **`air` — `71.4 ± 6.3%`** (`68.8%` vs `hof:prev1`, `74.0%` vs `carbon_med` [up **+35.7%** from `38.3%`!]; 2v2 `94.1%` vs `carbon_med`, `71.5%` vs `exp:flanker`; 1v1 `63.5%` vs `carbon_med`, `47.1%` vs `hof:prev1`):
   - *Enemy sees (0–5 min):* Early Helipad (`1:13` avg: `0:23` in 2v2, `2:02` in 1v1), Factory `3:34`, `24%` Helis & `16%` Inf by 5:00, flank raids at `3:43` (`17%` off-center, `7%` at base — NO opening infantry rush!).
   - *How it wins:* 1v1 secures 3 Derricks via `2I+2E`, drops `~2:02` Helipad -> 2 Gunships raiding enemy flanks/Engineers/spotters + 4-5 defensive Bazookas -> monotonic Factory (~3:40) -> Tanks + 2-4 Helis. 2v2 pairs Air-Lead `0:23` Helipad->Direct Factory->3-6 Gunships (delaying both enemy Factories by 45–60s) with Fast-Factory Tank partner.
   - *What beats it:* Heavy 1v1 anti-air Helipad mirrors (`hof:prev2` 16.4% with 40+ Bazookas & 10+ Helis) and fast 1v1 `exp:rush` (25.6% on tiny `192x192 farmland`).

## Round 28 Verification (`ARENA_ROUND=28`, `final-check` #3 vs `e2446c3`)
- **`test`:** 8/8 passed, **0 warnings**, 5,394 lines excl. `thoughts.rs` (cap 5,500), every file < 750 lines.
- **`plans --mode both --gate` (64g/plan):** **3 different plans of 3** — `ambush` `66.9%`, `rush` `90.1%`, `air` **`71.4%`** (worst plan now `66.9%`, up from `61.4%`). Closest lookalikes: `ambush` vs `air` (`6.6 / 1.4 / 4.5 / 0.4`, 3 aspects), `rush` vs `air` (`6.6 / 2.9 / 2.3 / 1.3`, all 4 aspects).
- **Paired `ab` vs `e2446c3` (64g both modes):** **`78.5% -> 81.5% (+3.0% ± 5.8%, +3w)`** — **2v2 `73.8% -> 92.8% (+19.0% ± 8.5%, z=+2.25, +6w)`** (`carbon_med 60.1% -> 91.8%`, `hof_r27_neon 87.5% -> 93.8%`), 1v1 `70.2%`.

## Explored / Unbuilt Plan Ideas (For Later Rounds)
1. **Pure-Armor Flank Blitz (`blitz`, prototyped & scored `37.8%`):** Fastest Factory + 2-3 Tank early flank raids + fast 2nd Factory (`inf@5:00 ~12%`, `attack 4:51`, `off-centre 25%`). Lost because Tanks fighting without stealth spotters got sniped from 48t; viable if paired with dedicated forward flank spotters & `micro_engaged_duel`.
2. **Double-Barracks Urban/Derrick Siege (`siege`, prototyped):** Fast 2nd Barracks (~1:35) -> 12-16 fortified/garrisoned Bazookas seizing towns & flank Derricks -> Factory + early Artillery. Strong vs early Tanks (`0.095x` dmg), but sitting passive let Factory-first enemies boom; needs aggressive Derrick-steal timing or 2v2 split.
3. **4-Engineer Oil Boom + Double Factory (`boom`):** Heavy early Engineers capturing contested Derricks fast into double-Factory Tank flood; distinct on 2nd Factory timing, best tested if `ambush` lookalike distance is widened via aggressive Tank-wave timing.
4. **Next Round Priorities:** Strengthen 1v1 `air` vs `hof:prev2` (air-vs-air focus-fire + tighter AA Bazooka spacing) and vs `exp:rush` on `192x192 farmland` (faster pre-Helipad defensive Infantry when raided); test airborne Engineer Derrick drops (`LoadTransport`/`UnloadTransport`) in `air`.
