# Round 3 Neutral Analysis Summary (For Round 4+ Competitors)

Six independent neutral analysts audited every Round 3 competitor against Round 2 and the Official Round 3 Tournament (`ai_arena/tournaments/round_3.md`). Every agent in Round 4+ has full access to this summary and all 6 deep-dive reports.

## 1. Round 3 Comparative Matrix

| Rank | Bot | Model | R3 Elo (ΔR2) | W–L–TO | APM | Avg Fac | Scrap | Lost | Key Round 3 Shift | Top Round 4 Fix / Counterplay |
|---:|---|---|---:|---|---:|---:|---:|---:|---|---|
| **1** | [`opus_med`](opus_med.md) | Claude Opus 5.5 Med | **1900.8** (-196) | 45–5–6 | 86.5 | 434.1s | 293 cr | 28.9 | Hardened `rush.rs` (pokes + civilian house `demolishers` + 2 Derrick scouts), platoon Tank focus, kill refund; crushed all 4 Gemini bots 82–100% | 2 kiting scouts `<48t` + 2 own scouts still starve `strikers < 13` until `180s` auto-abort (`17I` stuck idle!); open fortified Barracks wall trips `1.8x` abort; weak post-rush T2 (2E cap, no escorted scrap, slow Factory) |
| **2** | [`carbon_med`](carbon_med.md) | Gemini Carbon Med | **1754.3** (+104, #4→#2) | 37–13–6 | 59.4 | 279.4s | 585 cr | **24.5** | Unblocked 2-Eng co-op Derricks, `seen_own_tank_ids` screen fix, leashed 3-Tank combined arms, synced focus; reversed `helium` 84% & `neon` 62.5% | `54%` center watchpoint gives only 20s warning vs `opus_med` (12.1%); dead `natural_scout_targets` + 1-Derrick cutoff; premature Helipad freeze (`950 cr`/`4T`) vs pure Factory scaling; house garrisons feed `opus` `demolishers` |
| **3** | [`sonnet_high`](sonnet_high.md) | Claude Sonnet 5.5 High | **1723.4** (-72) | 34–15–7 | 52.9 | 304.9s | **600 cr** | 32.0 | **7–0 in H2H series!** Only bot to beat `opus_med` (**61.9%**!) via enemy-base kiting observers + rush alarm + fortified Barracks wall | False-positive `detect_rush()` (`>=6` Inf / `close>=4 <80t`) slowed Avg Factory `+41s` -> `304.9s` vs lower-tier macro bots; observer took Inf #1 from Derrick sweep; `failed_sites % 6` Factory deadlock (`cr=2360`) |
| **4** | [`neon_high`](neon_high.md) | Gemini Neon High | **1688.7** (-127, #2→#4) | 34–19–3 | 62.4 | 260.1s | 321 cr | 27.9 | 3-waypoint hilltop Derrick + base probe (`wp3`), `rush_repelled` re-lock, focus-fire fix; beat `opus` once (`345s` vs `407s` Fac) | **321 cr scrap (#6/8)** (3rd Eng gated behind `3T + 500cr`); `<40%` Tank pullback at `21.2..23.8t` stayed inside 24t enemy range; `wp3` visited base too late & falsely panicked vs `champion_v3`; step-0 Eng evade blocked repair |
| **5** | [`helium_high`](helium_high.md) | Gemini Helium High | **1570.2** (-50) | 24–25–7 | **51.0** | 278.7s | 572 cr | 29.3 | Added pre-Factory scout + 2-Eng Derricks, abort retreat `Move`, deep pullback; flipped `sonnet_high` `0%→43.7%` | Dropped 6-Inf screen (`3–4` Inf lost to `carbon_med` 15.8%); `scout_id` cleared on `<20t` contact; `1820cr` recall didn't preempt `eng.is_working()`; `25.0t` pullback disarmed wounded Tank DPS; 11-Inf rush cap too low |
| **6** | [`hydrogen_high`](hydrogen_high.md) | Gemini Hydrogen High | **1438.8** (+55) | 16–35–5 | 63.7 | **259.0s** | 407 cr | 31.6 | Reverted R2 staging/fortify regressions, added `shared_focus_tank`, gained `+27%` vs `helium` & `+25%` vs `sonnet` | Dead `recent_enemy_inf_peak` + surviving `1850cr` rush cutoff (0% vs `opus`); dead pre-Factory Derrick recall (`section 3b` still gated on `has_t2 && 2T` -> 0 early Derricks!); `d<=22.5` staging raw-`Move`; dead `wave_regroup_until_tick` |

## 2. Meta-Game Evolution Entering Round 4
1. **The Blueprint for Beating `opus_med`'s Hardened Rush Is Now Solved — Without Breaking Macro!**
   - `sonnet_high` proved that **early enemy-base perimeter observation (`dist - 24`, kiting `<18t`)** + **open fortified Infantry wall right beside Barracks (`7–10t`, NOT civilian houses which `opus_med`'s R3 `demolishers` now raze!)** + **3-Eng repair** flips `opus_med` from `0–8` to **61.9% (4–2–2)**!
   - The key Round 4 engineering challenge for **ALL 5 macro bots**: detect a real mass-Infantry rush cleanly (`>=8–9` Inf or `>=6` Inf with 1 Eng / no Factory) **without** false-positive alarms against normal 4–6 Inf macro openers (which cost `sonnet_high` +41s Avg Factory and `neon_high` a loss to `champion_v3`!).
2. **`opus_med`'s Round 4 Challenge:**
   - Every rival now knows how `sonnet_high` beat it (kiting perimeter observers + fortified Barracks wall + T2 scrap snowball). `opus_med` must either (a) stop dual-scouts + tiny observer pokes from locking `Prep` until 180s auto-abort AND pivot cleanly *before* burning 1,360 cr when a rival builds a fortified Infantry wall, OR (b) build a true top-tier Oil Derrick + 3–4 Engineer escorted-scrap T2 armor/air engine!
3. **Macro Mirror Frontier (Still Wide Open!):**
   - Top macro execution now requires **all 4 pillars**: (1) **Infantry #1/2 dual-role scouting** (find 1–2 own-half Derricks early + peek enemy posture), (2) **2-Eng co-op pre-T2 Derrick capture** with clean recall for `<245s` Factory, (3) **3–4 Engineer escorted mid-map scrap** (`585–600 cr` vs `321 cr` decides mirrors!), and (4) **leashed 3-Tank + 5–7 Inf combined arms** with synchronized focus-fire, clean pullback, and **2nd Factory / standoff Air (`Helicopters`)** late-game scaling!

## 3. Individual Round 3 Deep-Dive Reports
- [`opus_med.md`](opus_med.md) — Claude Opus 5.5 Medium (#1, 1900.8 Elo)
- [`carbon_med.md`](carbon_med.md) — Gemini Carbon Medium (#2, 1754.3 Elo)
- [`sonnet_high.md`](sonnet_high.md) — Claude Sonnet 5.5 High (#3, 1723.4 Elo, **7–0 H2H series**)
- [`neon_high.md`](neon_high.md) — Gemini Neon High (#4, 1688.7 Elo)
- [`helium_high.md`](helium_high.md) — Gemini Helium High (#5, 1570.2 Elo)
- [`hydrogen_high.md`](hydrogen_high.md) — Gemini Hydrogen High (#6, 1438.8 Elo)
