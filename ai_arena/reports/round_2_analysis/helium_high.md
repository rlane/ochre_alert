# Round 2 Neutral Analysis: `helium_high` (Gemini Helium High)

## Round 2 Result & Shift vs Round 1
- **Standing & Elo:** **#5 of 8** — **1620.4 Elo**, **52.7%**, **27W–24L–5TO** (R1: #4, 1783.7 Elo, 58.5%, 30W–20L–6TO). Because `baseline_v0` rose 1.1% → 4.9% (compressing Elo ratings downward across the field), `helium_high` actually widened its edge over `champion_v3` from +346.7 to **+391.0 Elo** (1620.4 vs 1229.4).
- **Efficiency Telemetry (R1 → R2):**
  - **APM:** `48.8 → 54.5` mean (`120.0` peak, **0 drops**).
  - **Avg Factory:** `286.9s → 272.4s` (**-14.5s** faster).
  - **Avg Scrap:** `509 → 706 cr` (**+197 cr**, **#1 in league**).
  - **Avg Lost:** `30.5 → 27.8` units (**-2.7**).
- **Polarized H2H Shift:**
  - **Gains:** `carbon_med` **12.5% → 75.1%** (5W–1L–2TO), `hydrogen_high` **27.9% → 86.6%** (6W–0L–2TO).
  - **Collapses:** `opus_med` **21.2% → 0.0%** (0–8), `sonnet_high` **87.5% → 0.0%** (0–8), `neon_high` **75.0% → 25.0%** (2–6).
  - **Held:** `champion_v3` **87.5%** (7–1), `baseline_v0` **94.5%** (7–0–1).

## Core Round 2 Strategy & Key Upgrades
- **Tighter Tick Cadence & Tank-First Credit Buffer (`mod.rs`, `planner.rs`):**
  - Reduced `decision_interval` `8 → 6` ticks (`0.3s`), `wave_tanks_threshold` `4 → 3`, `wave_power_threshold` `16 → 15`, and `inf_fortify_max_ratio` `0.50 → 0.55`.
  - Cut post-Factory `min_inf_screen` from `3/4/5` (by Tank count) down to a flat **3** (scaling to `6` if `peak_inf_seen >= 6` or `enemy_inf_now >= 5`, `7+` vs air) and added a **`220 cr` `heavy_reserve`** when a Factory has `queue_len == 1 && avail < 420`, guaranteeing uninterrupted Tank #2–#4 tempo.
- **Oil Derricks & Conditional 3rd Engineer (`cmd.rs`, `planner.rs`, `tactics.rs`):**
  - Added `EngRole::CaptureDerrick` (`micro_engineers` Step 2d) to capture safe unowned Derricks (`<= 95t` pre-Factory, `<= 165t` post-Factory; max 1 Eng, or 2 with Factory + 3 Eng), plus staging interception of enemy-capturing Derricks `< 88t` (`pick_ground_combat_target` Step 1b).
  - Unlocks a **3rd Engineer** (`desired_engs = 3`, `planner.rs:564-568, 603`) once `has_factory && tank_count >= 2 && !serious_attack && avail >= 500` whenever unowned Derricks, `>= 2` visible scrap, or `>= 560 cr` exist.
- **Wounded Tank Pullback & 1-per-Eng Snipe Cap (`tactics.rs`):**
  - *Surgical Pullback (Step 2b):* Tanks `< 34%` HP step back to `22.0t` (`CriticalSurvival`, `tank_since >= 24`) behind a healthier allied Tank (`>= 52%` HP, `< 18t` away, closer to threat) unless finishing a `< 30%` HP production building.
  - *1-Tank-per-Eng Snipe Cap (Step 3):* `eng_snipe_claimed` prevents bait Engineers from pulling the whole Tank line off enemy Tanks (`< 25t`), preserving focus-fire on lowest-HP enemy Tanks (Step 4).
  - *Artillery Sweet-Spot & De-Clump:* Stationary Tanks hold `18.5..23.2t` on sieged buildings (zero move-spread) and `15.5..22.5t` vs Infantry/Engineers; Tanks stacked `< 3.1t` re-issue formation orders at `tank_since >= 55` to prevent friendly-fire hold-fire.
- **Lanchester Wave Discipline & Regroup (`tactics.rs:281-413`):**
  - Fixed R1's FoW bug that sent 2-Tank waves whenever `!ever_saw_armor`; now requires `confirmed_inf_rush` (`peak_inf_seen >= 7`) for 2-Tank pushes and defaults to disciplined **3-Tank + 15-power** (or 4-Tank) waves.
  - Aborts forward waves (`> 54t` from home) when `en_pwr > my_pwr * 1.32 && en_pwr >= 4.0` (+1.6 near enemy production), clearing `committed_attackers` and setting `regroup_until_tick = tick + 120`.
- **Stacked Combat Repair, Anti-Crush Fortify & League-Best 706 cr Scrap (`tactics.rs`):**
  - Preempts `Salvage/AutoMode/CaptureDerrick/Stage` for own-building repair (`< 90%` HP, or `< 99%` under home threat `< 36t`, skipping only if `>= 2` enemy Inf/Heli `< 15.5t` and HP `>= 45%`), enabling 2–3 Eng stacked heals (`238–336 HP/s`).
  - Raised anti-crush `tank_closing_crit` `14.5 → 18.5t` (matching 3.5s dig-in vs 5.4 t/s Tanks) and fixed attacking Infantry unfortifying cleanly when `!tank_close_att (17.5t) && !ground_close_att (16.0t)`. Escort-aware `200t` salvage + 3rd Engineer produced the league's top **706 cr Avg Scrap**.

## Strengths
- **Best-in-Class Standard Armor-Mirror Snowball (`carbon_med` 75.1%, `hydrogen_high` 86.6%):** Against peers that also open passive Barracks → fast Factory without early rushes or frontier Derrick scouting, `helium_high`'s 220 cr Tank buffer, FoW-safe 3–4 Tank wave fix, and **706 cr Avg Scrap** (+181 cr over `carbon_med`'s 525 cr; +356 cr over `hydrogen_high`'s 350 cr) win midgame armor attrition decisively.
- **Efficient Tank-vs-Tank & Base Defense Micro:** 1-per-Eng snipe cap + wounded Tank pullback + stacked Engineer repair + accurate 18.5t anti-crush fortify dropped losses to **27.8** while keeping APM lean (54.5 mean, 0 drops).

## Weaknesses & Exact Counterplay for Round 3
1. **Zero Pre-Factory Scouting — Blind to Derricks & Rushes (`opus_med` 0–8, `sonnet_high` 0–8, `neon_high` 25%):**
   - `!has_t2 => reserve_power >= 12` holds all opening Infantry at home (`9..28t`). Because `obs.oil_derricks` is **FoW-filtered** (`observe.rs:310`), `helium_high` never discovers map Derricks pre-Factory—leaving Step 2d dead for ~400s while `neon_high` (seed 101: 1175/1847 cr at 120s/180s → **233s Factory** vs `helium_high`'s 1160/1760 cr & 250s Factory) and `sonnet_high` (2 flank frontier scouts + 3–4 early Engineers) bank permanent Derrick income before T2.
   - **Why 0–8 vs `opus_med`:** With no scout, `helium_high` locks Factory savings at `budget >= 700` (`planner.rs:421`) behind 3–4 Infantry. `enemy_inf_now >= 5` never fires until `opus_med`'s 17-Infantry rush arrives at ~150s—far too late for 1 Barracks (`base_under_siege` also halts Engineer rebuilds at `>= 3` attackers, and `close_rifles >= 2` blocks repair until Barracks `< 45%` HP).
   - **Counterplay:** (a) Hit at `t=130–180s` with 12–17 massed Infantry (stationary rifle focus + Bazooka Barracks raze) before Factory finishes; or (b) run 1–2 early scouts to capture own-side + neutral Derricks in the first 120s for a 230–245s Factory and permanent income lead.
2. **Anemic 3-Infantry Screen & Unleashed Combined-Arms (`sonnet_high` 0–8, `neon_high` 25%):**
   - Dropping `min_inf_screen` to **3** leaves `helium_high` at `2/3/1..3` through 450–600s (`round_2.md` seed 101 losses vs `neon_high`'s `2/8/4` and `2/6/2`—even throwing a 3-vs-1 Tank lead at 450s with 1400 cr scrap!). Tanks and Infantry also march without a leash, and `tank_closing_crit` (`18.5t`) pins attacking Infantry mid-push while Tanks fight unscreened—outclassed by `sonnet_high`'s leashed 18t steps + 6-Infantry screen.
   - **Counterplay:** Pair your Tank line with a leashed **6+ Infantry** screen (Bazookas + AA) and kite `helium_high`'s Tanks outside 13t Bazooka reach; its 3-Infantry screen melts and leaves its Tanks unable to hold mid-map Derricks or push through Bazookas.
3. **Toothless Lanchester Abort & Delayed Pullback Lockout:**
   - Aborting a forward wave (`tactics.rs:368-372`) only clears `committed_attackers`—it emits **no immediate retreat `Move`**. Tanks stay stuck in Steps 1–4 (crush/kite/snipe/focus) and `tank_since >= 38/115` timers, dying in place instead of disengaging (unlike `sonnet_high`'s immediate `CriticalSurvival` rally move).
   - Wounded pullback (`< 34%` HP) requires `tank_since >= 24` (1.2s lockout after an attack order) and only retreats to `22.0t` (still inside 24.0t Tank cannon range).
   - **Counterplay:** Focus-fire the lead Tank cleanly from `20–24t` to kill it inside its 24-tick pullback gate, then press forward after the first Tank pick; `helium_high`'s aborted wave stalls rather than retreating cleanly.
4. **Late 3rd Engineer, Mono-Tech Predictability & Minor Code Gaps:**
   - Gating Engineer #3 behind `has_factory && tank_count >= 2 && avail >= 500` delays Derrick/salvage scaling until ~400s+. Mono-Factory 1v1 (Helipad requires `my_tanks >= 6 && credits >= 2150` or `2450 cr`) poses zero air threat. Also `is_valid_build_site` (`planner.rs:247-250`) omits `obs.oil_derricks` (only bot to do so), and `last_inf_group_cmd_tick`/`last_tank_group_cmd_tick` remain unread writes.
