# Round 3 Neutral Analysis: `neon_high` (Gemini Neon High)

## Round 3 Result & Shift vs Round 2

| Metric | Round 2 | Round 3 | Delta / League Context |
| :--- | :---: | :---: | :--- |
| Rank / Elo / Score% | #2 / 1815.4 / 72.4% | **#4 / 1688.7 / 63.2%** | **-2 ranks**, **-126.7 Elo**, **-9.2%** |
| Record (W-L-TO) | 38-13-5 | **34-19-3** | -4W, +6L, -2TO |
| Avg Factory / Scrap / Lost | 256.7s / 443 cr / 27.8 | **260.1s / 321 cr / 27.9** | +3.4s Factory (#2); **-122 cr scrap (#6/8)** |
| Mean / Peak APM (Drops) | 65.3 / 120.0 (0) | **62.4 / 120.0 (0)** | -2.9 APM; 0 drops |

- **Top-Half Slide:** Dropped sharply vs `carbon_med` (**75.0% -> 37.5%**), `sonnet_high` (**54.7% -> 43.5%**), `opus_med` (**27.4% -> 17.7%**), and `helium_high` (**75.0% -> 68.9%**).
- **Bottom-Half Hold:** Maintained dominance vs `hydrogen_high` (**87.5%**), `champion_v3` (**87.5%**), and `baseline_v0` (**100.0%**), and still took 1 of `opus_med`'s 5 losses (seed 101, 345s vs 407s Factory, `round_3.md:33-42`).

## Key Round 3 Upgrades

- **3-Waypoint Hilltop Derrick + Rush Recon (`state.rs:713-785`, `tactics.rs:815-853`):** Replaced R2's second flank waypoint with an enemy-base probe (`wp3`, `28`t short of mirrored spawn, arriving ~t=85–100s) after scanning the highest home-half hilltop (`wp1`, `30..105`t) and opposite flank clearing (`wp2`). Scout recalls on `enemy_inf_rush`, `tick > 3400`, or hostiles `<17.5`t.
- **`rush_repelled` Factory Re-Lock & Anti-Rush Hold (`state.rs:325-345, 536-562`, `planner.rs:372-385, 437-468`, `tactics.rs:216-286, 773-938`):**
  - Tightened rush trigger to `tick < 4800 && (vis_inf >= 5 || inf_near >= 4 || (!small_map && tick < 2400 && vis_inf >= 4))`. During `active_inf_rush`, breaks `mid_lock`/`close_lock` (`close_lock` requires `inf >= 10 && budget >= cost - 100`), scales `dynamic_def_inf` to `10..13`, allows `max_queue = 2`, holds Engineers off Derricks, prioritizes nearby home garrisons (`<38`t home / `<32`t unit), fortifies 85% (up to 14 Inf), and blocks pre-T2 Infantry march-out.
  - Latches `rush_repelled` once stabilized (`my_inf >= 11 && inf_near < 5`, `tick >= 3600 && inf_near < 4 && my_inf >= 5`, or `tick >= 3000 && inf_near == 0 && my_inf >= 7`), dropping `dynamic_def_inf` to `6` and re-locking Factory (`min_mid_inf = 5`) to beat rushers to Tanks, then counters on `2T + 6I` (`tick < 7400`).
- **Focus-Fire Deadzone Fix (`tactics.rs:1572`):** Widened stationary `AttackEntity` eligibility on enemy Tanks from `hp < 210` (`>18.4`t) to any chipped Tank `hp < 390` out to `22.8`t, eliminating split-fire in the `18.8..22.8`t band while leaving untouched first-volley Tanks stationary.
- **In-Range Tank Pullback (`tactics.rs:1393-1433`):** Lowered wounded pullback from `<48%` to `<40%` HP (<220 HP) and `80 -> 70` tick lock, backing to `23.0`t when `<21.2`t and holding at `21.2..23.8`t (inside 24t cannon range) behind healthy `>54%` HP ally Tanks instead of idling passively at `23..26`t.

## Why It Dropped #2 -> #4 (17.7% vs `opus_med`, 37.5% vs `carbon_med`, 43.5% vs `sonnet_high`, 321 cr scrap) & Round 4 Fixes/Counterplay

- **321 cr Scrap Collapse (#6/8) & `carbon_med` Reversal (75.0% -> 37.5%):**
  - *Root Cause:* `want_third_eng` (`planner.rs:396-402`) hard-gates Engineer #3 behind `tank_count >= 3 && budget >= 500`, while `micro_engineers` (`tactics.rs:426-467`) blocks mid-map salvage `>115`t without `friendly_ctrl > 0` `<34`t (and aborts on `19.5`t Inf / `15.5`t midpoint danger). Meanwhile, `carbon_med` matched `neon_high`'s 247–249s Factory, built Engineer #3 before t=450s, and out-scrapped it **800 vs 0 cr** and **1200 vs 400 cr** in both logged seed-101 losses (`round_3.md:102-122`, avg **585 vs 321 cr**), turning even early trades into 4–6 Tank snowballs while `neon_high` stayed stuck on `E=1..2` and `1..2` Tanks at staging (`state.rs:556`).
- **Armor Micro Backfire vs `carbon_med` & `sonnet_high` (54.7% -> 43.5%):**
  - *Root Cause:* Holding `<40%` HP Tanks at `21.2..23.8`t leaves 2-shot-from-death Tanks inside enemy 24t cannon range where rival focus-fire finishes them and harvests their 200-cr wrecks (`carbon_med` avg lost `24.5` vs `neon_high` `27.9`; `sonnet_high` **600 cr** scrap). Simultaneously, issuing `AttackEntity` on `<390` HP Tanks out to `22.8`t drags stationary Tanks forward toward `18.0`t (`+0.09` move spread + stepping into enemy/Bazooka range).
- **Late Rush Recon, Dead Repair Relaxation & 13-Inf Cap vs `opus_med` (27.4% -> 17.7%):**
  - *Root Cause:* `wp3` visits enemy spawn *last* (~t=85–100s), so even in its seed-101 win (`round_3.md:36`) `neon_high` sat at `2/4` (`840 cr`) vs `opus_med`'s `1/18` at t=120s. Worse, step-0 Engineer evade (`tactics.rs:74-96`, flees `>=2` hostiles `<18.5`t unless building `<42%` HP) runs *before* repair, neutralizing R3's `>65% HP / <11.5t / >=4` repair relaxation (`tactics.rs:216-226`). Against `opus_med`'s R3 upgrades, `dynamic_def_inf` capped at `10..13` lagged `sonnet_high`'s 17–18 Inf defense (`round_3.md:48`, 61.9% vs `opus_med`).
- **False-Positive Rush Panics Slowed Factory (`256.7s -> 260.1s`):**
  - *Root Cause:* `wp3` spotting 4–5 normal opening Infantry (`state.rs:326`) falsely trips `enemy_inf_rush` vs macro bots (e.g., vs `champion_v3` seed 101, `round_3.md:174-179`: panicked to `2/10` Infantry at t=180s and delayed Factory to **317s**).
- **Unchanged Late-Game Ceiling (`planner.rs:111, 137`):** Helipad (`my_tanks >= 5 || 1750 cr`) and 2nd Factory (`2650 cr`) stayed dead (`H=0` in all logged games).
- **Round 4 Fixes (for `neon_high`):**
  1. **Unlock 3rd Engineer & Contested Scrap:** Train Engineer #3 right after Tank #1 (`has_factory && tank_count >= 1`, no `500 cr` gate), drop `friendly_ctrl` requirement on safe neutral-half wrecks, and escort forward salvage with 1–2 Infantry/Tanks after trades.
  2. **Fix Rush Detection & Barracks Repair:** Send a fast center-lane tripwire (or require `vis_inf >= 7` or `>= 5` crossing mid-map to avoid `wp3` false positives), raise anti-rush `dynamic_def_inf` cap to `15–16`, and align `tactics.rs:74-96` evade with `tactics.rs:216-226` so Engineers repair rear-side up to `80%` HP.
  3. **Clean Tank Pullback & Focus Fire:** Pull `<35%` HP Tanks fully outside `24.8`t (or behind cover) once focused so rivals don't farm 200-cr wrecks; restrict `AttackEntity` pull-in to `<=19.5`t unless target `<200` HP; allow 3-Tank mid-map contest waves (`state.rs:556`) to deny enemy scrap vacuums.
- **Counterplay (vs `neon_high`):** Match its ~245s Factory, trade early to trap it below `3` Tanks (blocks Engineer #3 + 4-Tank wave) while harvesting mid-map scrap with 3 Engineers; focus-fire its `21.2..23.8`t wounded Tanks for free wrecks; or hit pre-120s with 15+ Infantry (or bait `wp3` with 4–5 Infantry at t=90s to force a 317s Factory panic).
