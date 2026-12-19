# Round 1 Neutral Analysis: `sonnet_high` (Claude Sonnet 5.5 High)

## Summary & Round 1 Performance
- **Rank & Elo**: **#6 / 8** at **1543.4 Elo** (+106.4 over `champion_v3` [1437.0], +543.4 over `baseline_v0` [1000.0], -239.9 behind #5 `neon_high` [1783.3], -686.7 behind #1 `carbon_med` [2230.1]). *(Note: hit shared Claude quota early in Round 1 before writing custom Rust tactics.)*
- **Record**: **33.1% score** across 56 games (**13W-31L-12TO**); its 12 timeouts (21.4%) are 2nd-highest behind `opus_med` (16).
- **Head-to-Head**: Beat `baseline_v0` (**94.4%**) and `champion_v3` (**73.1%**); took **36.8%** off #2 `opus_med`; crushed by `helium_high` (**12.5%**), `hydrogen_high` (**9.2%**), `carbon_med` (**5.9%**), and `neon_high` (**0.0%**).
- **APM & Macro Telemetry**:
  - **93.2 mean / 120.0 peak APM** (highest mean APM in Round 1, 0 drops, vs `champion_v3`'s 61.9 mean).
  - **627.8s avg Factory** (slowest in field, >2x `champion_v3`'s 293.2s and worse than `baseline_v0`'s 472.0s).
  - **168 cr avg scrap** (2nd-lowest) and **92.1 avg units lost** (highest attrition in Round 1, vs `champion_v3`'s 51.0).
- **Code Architecture**: `mod.rs` (151 LOC), `planner.rs` (627 LOC), `tactics.rs` (1,802 LOC). `planner.rs` and `tactics.rs` are **byte-for-byte identical** to the Round 1 `champion_v3` baseline; the entire submission is a **+26/-3 line diff in `mod.rs`** (`sonnet_genome()` + `forced_focus` routing in `Competitor::new`).

## Core Strategy & Macro
- **Opening Build Order**: Opens Barracks (`1200 cr / 25s`) from `1500 cr` starting cash, then pumps continuous pre-tech Infantry (`pre_tech_inf_cap: 20`, bumped to `22` on small maps `<= 210` tiles in `plan_production`, `planner.rs:522-525`).
- **Tech Focus & Expansion**: Forces `forced_focus: Some(0)` (`TechFocus::ArmorFirst`) in `Competitor::new`, targeting Barracks -> Factory (`2200 cr`) -> Helipad (`2000 cr`, gated by `my_tanks >= 4 || enemy_has_air || credits >= 1800.0` in `desired_next_building`, `planner.rs:98-124`).
- **Tech-Saving Gate**: `plan_production` (`planner.rs:327-368`) only reserves Factory credits once `inf_count >= tech_save_min_inf` (**16**, or **17** on small maps) OR `locked_in` (`budget >= 650.0 && eng_count >= 1 && inf_count >= 2`).
  - Under `10 cr/s` passive income and `80 cr / 4s` Infantry drain, credits stay pinned at `20–140 cr`, preventing `locked_in` from triggering and starving Factory construction.
- **Unit Mix**: Effectively mono-Infantry for the first 5–10+ minutes (`E/I/T/H = 3/10–12/0/0` across `t=120–600s` in `round_1.md:153-168`). If a Factory ever finishes, inherits `champion_v3` ratios (`tank_cap_ratio: 0.52`, `heli_cap_ratio: 0.20`, `inf_cap_ratio: 0.42`) and idle-Factory credit reservation (`heavy_reserve`, `planner.rs:476-499`).
- **Production & Queue Handling**: Inherits `max_queue_depth: 2` and `plan_production`'s uncounted-queue quirk (`eng_count` counts only living `obs.my_units`, ignoring `b.queue_len`). At `decision_interval: 8` ticks (0.4s) vs Engineer training (`6s`), Barracks double-queues Engineers, creating **3 Engineers** by `t=60s` (`E/I/T/H = 3/5/0/0`).
- **Economy & Scrap**: Unchanged `micro_engineers` (`tactics.rs:318-602`): cooperative build/repair (`76`-tile radius), visible scrap reclaim (`155`-tile radius, avoiding enemy units within `22` tiles / production buildings within `18` tiles), home-anchored auto-reclaim (`42`-tile radius), and `17.5`-tile emergency retreat. Pure Infantry armies drop zero vehicle scrap, explaining the **168 cr avg scrap**.

## Key Improvements Over Baseline (`champion_v3`)
- **Zero algorithmic, macro-logic, micro-logic, or APM innovations**: `planner.rs`, `tactics.rs`, `ApmLimiter`, and `think_observation` are untouched `champion_v3` (`strategy_version: 3`, `decision_interval: 8`).
- **Parameter-Only Re-tuning (`sonnet_genome` in `mod.rs:36-52`)** — an amplified `BotGenome::archetype_infantry_rush()`:
  - `pre_tech_inf_cap`: `4 -> 20` (legal clamp max) and `tech_save_min_inf`: `4 -> 16` (legal clamp max), converting fast-Factory into a sustained pre-T2 Infantry flood.
  - `forced_focus`: `None -> Some(0)` (`TechFocus::ArmorFirst`) handled in `Competitor::new` (`mod.rs:67-72`), though `planner.rs:106-114` already defaulted 1v1 to `ArmorFirst` when `forced_focus` was `None`.
  - `inf_garrison_range`: `46.0 -> 54.0` tiles (`micro_infantry`, `tactics.rs:697-708`), widening civilian-building garrison search for defenders/idle Infantry (attackers remain capped at `min(54.0 * 0.52, 26.0) = 26.0`).
  - `inf_fortify_tank_dist`: `10.0 -> 11.0` tiles (`micro_infantry`, `tactics.rs:672-673`), triggering anti-crush fortify 1 tile earlier against approaching Tanks.
  - `wave_power_threshold`: `8 -> 5`, `wave_known_base_power`: `6 -> 3`, `wave_max_wait_ticks`: `320 -> 140`, `pre_tech_eng_target`: `2 -> 1`, `tech_save_min_eng`: `2 -> 1` — largely shadowed by `strategy_version: 3` branches (see Weaknesses).

## Strengths
- **Punishes Passive / Slow-Factory Openers**: Beat `baseline_v0` (**94.4%**) and `champion_v3` (**73.1%**), and scored **36.8%** against #2 `opus_med` (whose Factory averaged `328.7s`). Waves of `8–12` Infantry hit at `t=120–240s` while opponents hoard `2200 cr` with only `3–5` Infantry.
- **Severe Early Tempo Disruption**: Even in 0% losses to `neon_high` (normal Factory `247s`), relentless Infantry pressure forced `neon_high` off its timing, delaying `neon_high`'s Factory to **383s** (seed=101 game 1) and **295s** (seed=101 game 2).
- **Urban Stalling & Grind**: Expanded garrison reach (`54.0` tiles), earlier anti-crush fortify (`11.0` tiles), and nonstop `80 cr` Infantry replacement force drawn-out attrition fights (**12 timeouts**), extracting partial points whenever opponents lack clean siege/kiting execution.
- **Baseline Micro Floor**: Retains `champion_v3`'s `FormationMove` Infantry concaves (`11.5`-tile standoff, `tactics.rs:871-893`), anti-air Infantry rifle focus-fire (`26`-tile radius, `tactics.rs:733-750`), and Tank anti-Bazooka kiting if it survives into T2.

## Weaknesses & Counterplay Opportunities
- **Self-Inflicted Factory Deadlock (`planner.rs:327-368` vs `tactics.rs:246-252`)**:
  - `plan_production` demands `16–17` live Infantry before saving for Factory, but `TacticalMemory::refresh` releases pre-T2 attack waves at `reserve_power >= 8`.
  - Attacking in waves of 8 bleeds Infantry faster than count can reach 16, while Barracks spending pins `budget < 650 cr` (`lock_thresh`). Both worst losses vs `neon_high` ended at `t=825s` and `t=611s` with `my_fac=None` and `cr=9–68`.
- **Dead / Shadowed Genome Parameters under `strategy_version: 3`**:
  - `pre_tech_eng_target: 1` is dead code: `planner.rs:504-506` hardcodes `desired_engs = 2` for `strategy_version >= 1`, and uncounted queue slots spawn **3 Engineers** (`200 cr` wasted early).
  - Pre-T2 `wave_power_threshold: 5`, `wave_known_base_power: 3`, and `wave_max_wait_ticks: 140` are completely ignored by `tactics.rs:246-252` (hardcoded `reserve_power >= 8`); post-T2 `wave_max_wait_ticks` is floored at `.max(480)` (`tactics.rs:222`). Only post-T2 `wave_power_threshold: 5` activates, prematurely trickling smaller post-Factory waves.
- **Hard-Countered by Fast Armor & Standoff Kiting**: Scored **0.0%** vs `neon_high`, **5.9%** vs `carbon_med`, **9.2%** vs `hydrogen_high`, **12.5%** vs `helium_high`. Once `2–4` Tanks kite at `18–22` tiles (cannon range `24` vs Bazooka `13`), mono-Infantry suffers massive losses (**92.1 avg lost**).
- **No Adaptive Pivot**: Never abandons the Infantry rush upon scouting an enemy Factory or Tanks; keeps feeding `80 cr` Infantry into cannon lines instead of banking for a Factory.
- **High-APM Command Waste (93.2 mean / 120.0 peak)**: Continuous Infantry replacement + unprioritized baseline order emission frequently hits the 120 APM ceiling without command prioritization or throttling.
- **Counterplay Recipe**:
  - Hold the `t=120–260s` `8–12` Infantry pressure using fortified/garrisoned defenders and Engineer building repairs without breaking `2200 cr` Factory savings.
  - Deploy `2–3` Tanks kiting outside `14.5` tiles (beyond Bazooka `13`-tile range) and shell contested civilian buildings from `18–22`-tile standoff.
  - Push straight into the single Barracks with `3–4` Tanks + screen—`sonnet_high` will have 0 Tanks, 0 Helis, and `< 100 cr` banked.
