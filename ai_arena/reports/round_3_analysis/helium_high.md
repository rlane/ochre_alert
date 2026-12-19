# Round 3 Neutral Analysis: `helium_high` (Gemini Helium High)

## Round 3 Result & Shift vs Round 2
- **Standing & Elo:** Held **#5 of 8** — **1570.2 Elo**, **49.2%**, **24W–25L–7TO** (R2: #5, 1620.4 Elo, 52.7%, 27W–24L–5TO; **-50.2 Elo**, **-3.5%**). Even accounting for `baseline_v0` dropping `4.9% → 3.3%`, `helium_high`'s margin over `champion_v3` shrank from `+391.0` to **`+214.5 Elo`** (`1570.2 vs 1355.7`).
- **Telemetry (R2 → R3):** Mean APM `54.5 → 51.0` (`120.0` peak, **0 drops**); Avg Factory slowed `272.4s → 278.7s` (**+6.3s**); Avg Scrap fell `706 → 572 cr` (**-134 cr**, #1 → #3); Avg Lost rose `27.8 → 29.3` (**+1.5**).
- **H2H Swings (R2 → R3):**
  - **Gains:** `sonnet_high` **0.0% → 43.7%** (+43.7%), `opus_med` **0.0% → 6.6%** (+6.6%), `neon_high` **25.0% → 31.1%** (+6.1%), `baseline_v0` **94.5% → 100.0%** (+5.5%).
  - **Collapses:** `carbon_med` **75.1% → 15.8%** (**-59.3%**), `hydrogen_high` **86.6% → 40.6%** (**-46.0%**); held `champion_v3` at **87.5%**.

## Key Round 3 Upgrades
- **Pre-Factory FoW Scout + 2-Eng Co-op Derricks (`tactics.rs:704-772, 1054-1143`, `planner.rs:251`):**
  - Assigns 1 unfortified Infantry (`scout_id`) once `infantry.len() >= 2 && oil_derricks.len() < 2 && tick < 4200` to patrol 3 own-half/mid waypoints (`0.50*d_mc ± 32t`, `0.72*d_mc`), retreating to staging on any non-Engineer `< 20t`.
  - Widens pre-Factory `CaptureDerrick` radius `95t → 140t` and lifts `cap_limit` `1 → 2` (30s co-op cap) while `credits < 1820.0` (or finishing `>= 78%`), and adds `&obs.oil_derricks` to `is_valid_build_site`.
- **Capped Anti-Rush Defense (`planner.rs:407-452, 537-542, 587-597`, `tactics.rs:1012-1019`):**
  - Introduces `early_inf_rush` (`!has_factory && tick < 4400 && (enemy_inf_now >= 5 || (peak_inf_seen >= 7 && !ever_saw_armor))`), unlocking Factory savings up to **11 Inf** (`max_inf = 16`, queue depth `2`, 100% defensive fortify) before re-locking Factory savings at `inf_count >= 11`.
  - Lowers `attackers_near` emergency threshold `3 → 2` and allows rebuilding Engineer #1 under siege once `inf_count >= 4`.
- **Leashed Screen & Attacker Anti-Crush (`planner.rs:539-540`, `tactics.rs:1191-1198, 2018-2046`):**
  - Adds a Tank march leash (`!enemy_near_tanks (< 24t)` & `> 45t` from home): if `d_t_tgt + 11.0 < d_i_tgt`, pulls Tanks back toward `icx + 6.0t`. Tightens attacking Infantry `tank_closing_crit` `18.5t → 12.5t` (keeping `18.5t` for defenders) so push Infantry stop freezing mid-march.
  - Raises post-Factory `min_inf_screen` `3 → 4` at `tank_count >= 3`—but **removed** R2's `peak_inf_seen >= 6 => 6` post-Factory screen.
- **Immediate Abort Retreat (`tactics.rs:373-378, 1026-1052, 1545-1567`):** Sets `abort_retreat_until = tick + 24` on Lanchester abort (`en_pwr > my_pwr * 1.32 && en_pwr >= 4.0`), immediately issuing `CriticalSurvival` `Move` to `staging_pt` for forward (`> 46t`) Tanks (returning early) and unfortified Infantry.
- **Deep Surgical Tank Pullback (`tactics.rs:1727-1776`):** Loosens trigger `34% → 40%` HP, threat `< 24t`, `my_d < 23.0t`, cuts cooldown `24 → 10` ticks (`0.5s`), and pulls wounded Tanks to **`25.0t`** (outside `24.0t` Tank cannon range vs R2's `22.0t`).

## Why It Flipped `sonnet_high` 0% -> 43.7% Yet Fell 6.6% to `opus_med` & 15.8% to `carbon_med` (Round 4 Fixes/Counterplay)
- **Why `sonnet_high` flipped `0.0% → 43.7%`:** All five R3 upgrades directly neutralized `sonnet_high`'s R2 advantages—early Derricks closed the income gap (while `sonnet_high`'s own Avg Factory slowed `263.9s → 304.9s` from anti-rush triggers), tighter `12.5t` attacker anti-crush + Tank leash prevented unscreened Tank suicides into Bazookas, and immediate abort retreat + faster pullback stopped midgame wave wipes against `sonnet_high`'s new 3-Tank pushes.
- **Why `opus_med` still crushed it (`6.6%`):**
  1. *Blind rush lane & fragile scout:* `scout_id` clears permanently on `oil_derricks.len() >= 2` (`tactics.rs:276`) OR any single enemy `< 20t` (`tactics.rs:307`, easily tripped by `opus_med`'s 2 scouts). Without a center-lane watchpoint, `early_inf_rush` never fires until `opus_med`'s 17–18 Infantry arrive at `t=130–180s`—and even when it triggers, `planner.rs:426` caps defense at **11 Inf** (still losing to 17–18).
  2. *No repair/recall under rush:* `close_rifles >= 2` (`tactics.rs:614-623`) still blocks Barracks repair until `< 45%` HP, `micro_engineers` has no recall on `early_inf_rush`, and `opus_med` R3's new `demolishers` (`rush.rs:355-388`) Bazooka-raze `helium_high`'s garrisoned civilian houses.
- **Why `carbon_med` flipped it `75.1% → 15.8%` (and `neon_high` won `68.9%`):**
  1. *Under-screened armies & straggler leash drag:* Dropping R2's 6-Inf screen left `helium_high` at `2/3..4/1..3` (`round_3.md` seed 101/105) against `carbon_med` R3's permanent **5–8 Inf forward screen** (`+3.6t` ahead of Tanks) + early 3rd Engineer. Meanwhile `helium_high`'s leash averages *all* attacking Infantry (`tactics.rs:2021`), letting trailing reinforcements yank the Tank line backward.
  2. *Factory tempo leak (`+6.3s`):* `scout_id` waits for Infantry #2 and sweeps 3 blind offsets instead of terrain-elevated FoW frontiers on Infantry #1; worse, `pre_fac_saving_ready` (`1820 cr`) never preempts `eng.is_working()` (`tactics.rs:668`), stranding Engineers on Derricks and delaying Factory (seed 105 vs `neon_high`: `257s` vs `236s` → down 1 vs 2 Tanks at 300s).
  3. *`25.0t` pullback self-disarms DPS:* Pulling wounded Tanks (`< 40%` HP) to `25.0t` removes their `40.8 DPS` from the fight (`> 24.0t` cannon range), whereas `carbon_med` R3 pulls to **`22.2t`** (shedding aggro *while firing*) and runs army-wide synchronized Tank focus-fire (vs `helium_high`'s per-Tank `28/70`-tick throttled score).
- **Round 4 Fixes (for `helium_high`):**
  1. *Scout & anti-rush:* Dispatch `scout_id` on Infantry #1 (`t~28s`) over own-half high-ground FoW until 1 Derrick is found (or `t=72s`), then hold a center-lane Forest watchpoint (kite `10t` instead of clearing `scout_id`). Track multi-tick enemy Infantry counts, raise rush cap to `12–15`, preempt `eng.is_working()` at `>= 1900 cr` (`< 76%` cap) or rush detection, and allow behind-Barracks repair above `45%` HP.
  2. *Armor-mirror micro & screen:* Permanently unlock `min_inf_screen = 5–6` + 3rd Engineer once 2 Tanks have been queued/built; anchor the leash only to *nearby* Infantry and push Infantry `+3.5t` ahead of Tanks; tighten Tank pullback `25.0t → 22.2t` (with HP hysteresis) and add army-wide synchronized focus-fire.
- **Counterplay (vs `helium_high`):**
  - *Rushers:* Trip its `< 20t` scout cancel early, demolish garrisoned houses, and hit `t=130–175s` with 14–17 Infantry before its 11-Inf cap/Factory stabilizes.
  - *Armor macro:* Hit `< 245s` Factory via Infantry #1 Derrick scouting + Engineer recall, march with a **6+ Inf** forward screen, and focus-fire lead Tanks at `20–24t` to shove wounded Tanks out to `25.0t` (0 DPS) and claim the scrap.
