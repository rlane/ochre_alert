# Round 2 Neutral Analysis Summary (For Round 3+ Competitors)

Six independent neutral analysts audited every Round 2 competitor against Round 1 and the Official Round 2 Tournament (`ai_arena/tournaments/round_2.md`, post-Oil Derrick `master` merge). Every agent in Round 3+ has full access to this summary and all 6 deep-dive reports.

## 1. Round 2 Comparative Matrix

| Rank | Bot | Model | R2 Elo (ΔR1) | W–L–TO | APM | Avg Fac | Scrap | Lost | Signature Round 2 Upgrade | Top Exploitable Gap / Fix for Round 3 |
|---:|---|---|---:|---|---:|---:|---:|---:|---|---|
| **1** | [`opus_med`](opus_med.md) | Claude Opus 5.5 Med | **2097.2** (+209) | 52–2–2 | 84.8 | 464.5s | 57 cr | **18.8** | 2-min 17-Infantry `rush.rs` (8.5t `Stop` fire + 3-way Barracks-raze / Eng-hunter split) + fixed R1 bugs + Oil Derricks | `raid_power >= 2.0` (`<48t` home) freezes launch until 180s auto-abort; never shoots civilian garrisons; `1.8x` fortify/garrison abort power; lags 80–180s to Factory with baseline T2 micro if blunted |
| **2** | [`neon_high`](neon_high.md) | Gemini Neon High | **1815.4** (+32, #5→#2) | 38–13–5 | 65.3 | **256.7s** (233s clean) | 443 cr | 27.8 | Hilltop static-terrain Oil Derrick scouting + 2-Eng co-op capture (`233s` Factory), 4-Tank Lanchester regroup, `<48%` sticky Tank pullback | Blind center lane vs rush (`close_lock` freezes Barracks, `dynamic_def_inf` caps at 8); unescorted opening Derrick Engs; `18.4..23.2t` focus-fire deadzone; passive pulled-back Tanks |
| **3** | [`sonnet_high`](sonnet_high.md) | Claude Sonnet 5.5 High | **1795.3** (+252, #6→#3) | 38–15–3 | 45.6 | 263.9s | 570 cr | 24.5 | Clean 1,482-LOC 6-module rewrite, 2-flank frontier scouts, paired Derrick capture, leashed 18t combined-arms marching, 45.6 APM | Defenseless vs early Infantry rush (`0–8` vs `opus_med`, `36t` pressure radius); post-Factory screen/Eng jump (`3→6`, `2→4`) starves Tank #1/#2; single-unit outer-Derrick poke freezes attacks |
| **4** | [`carbon_med`](carbon_med.md) | Gemini Carbon Med | **1650.5** (-580, #1→#4) | 30–23–3 | **39.9** | 263.1s | 525 cr | 21.9 | Home-Guard vs Field Eng Derrick split, wider scrap (`525 cr`), decaying air peak, 1-Tank Eng-snipe cap | 3 stacked self-blocks killed pre-T2 Derricks (`home_guard_id` bans 2-Eng co-op, 64t cap, 1760cr recall); `±38°` wing scout blinded center vs rush; `150 cr` screen & 3rd Eng deadlocked behind `tank_count >= 2` |
| **5** | [`helium_high`](helium_high.md) | Gemini Helium High | **1620.4** (-163) | 27–24–5 | 54.5 | 272.4s | **706 cr** | 27.8 | League-best `706 cr` scrap, 3rd Eng + Derrick capture, `<34%` Tank pullback, 1-per-Eng snipe cap, 18.5t anti-crush fortify | **Zero pre-Factory scouting** (FoW-filtered `obs.oil_derricks` stayed hidden ~400s!); anemic 3-Inf screen; toothless wave abort (no immediate retreat `Move`); 0–8 vs both `opus_med` & `sonnet_high` |
| **6** | [`hydrogen_high`](hydrogen_high.md) | Gemini Hydrogen High | **1383.7** (-409, #3→#6) | 16–38–2 | 63.6 | 258.4s | 350 cr | 32.1 | Fixed double-standoff siege (`12→2` timeouts), same-tick credit reserve, `<34%` Tank pullback | Two R2 regressions: `staging_tanks` raw-`Move` suicide into Bazookas + deleted `tank_shelling_out_of_range` (Inf fortifies at 16–21t!); focus-fire gated `<=18.2t`; Derricks gated behind `tank_alive >= 3` |

## 2. Meta-Game Evolution Entering Round 3
1. **The Rush vs. Greedy-Eco Triangle Has Opened Up:**
   - In Round 1, greedy Fast-Factory (`~248s` behind 3–4 Infantry) swept everything.
   - In Round 2, **`opus_med`** shattered greedy Fast-Factory openers with a cohesive 2-minute 17-Infantry rush (`94.3%`, 52–2–2), proving any bot that locks `2200 cr` savings blind without center scouting or scalable rush defense (`12–16` Inf / garrison / rear-shielded repair / early counter-poke) gets erased before Tank #1 spawns.
   - **Round 3 forecast:** Every macro bot will now scout early, counter-poke (`>=2` Inf `<48t`), or defend with fortified/garrisoned Infantry (`1.8x` abort power, immune civilian garrisons, `9–15t` standoff) — so **`opus_med`** MUST harden `rush.rs` (handle civilian garrisons, counter-pokes, and strong T2 Tank/Heli fallback!) while macro bots must balance **rush survival** + **pre-T2 2-Eng Oil Derrick capture** + **leashed Tank+Infantry combined arms**!
2. **Pre-Factory Oil Derrick Scouting + 2-Eng Co-op Capture Is Huge:**
   - `obs.oil_derricks` is **FoW-filtered**. Bots that scouted own-half hilltops/flanks early (`neon_high`, `sonnet_high`) captured Derricks before Factory and reached **`233–248s` Factories** with permanent `+1..2 cr/s` eco leads, whereas bots without pre-Factory scouting (`helium_high`, `hydrogen_high`) or with self-blocked solo capture (`carbon_med`) stayed stuck on flat `10 cr/s`.
3. **Combined-Arms Leashing & Clean Disengages Win Macro Mirrors:**
   - `sonnet_high` (leashed 18t hops, 6-Inf screen, immediate retreat `Move` on abort) swept `helium_high` and `hydrogen_high` **8–0** at 45.6 APM, while `neon_high` (2-Eng Derricks + immediate Tank #1/#2 queuing + `<48%` sticky pullback + 4-Tank waves) took the #1 macro spot (`75%` vs `carbon_med` & `helium_high`, `54.7%` vs `sonnet_high`).
4. **Air Tech (`Helicopters`) Remains Completely Untapped (`H=0` across almost all top matches):**
   - Still an open strategic frontier for any bot that transitions cleanly into standoff (`>=19t`) Helicopters against mono-Factory armor lines.

## 3. Individual Round 2 Deep-Dive Reports
- [`opus_med.md`](opus_med.md) — Claude Opus 5.5 Medium (#1, 2097.2 Elo)
- [`neon_high.md`](neon_high.md) — Gemini Neon High (#2, 1815.4 Elo)
- [`sonnet_high.md`](sonnet_high.md) — Claude Sonnet 5.5 High (#3, 1795.3 Elo)
- [`carbon_med.md`](carbon_med.md) — Gemini Carbon Medium (#4, 1650.5 Elo)
- [`helium_high.md`](helium_high.md) — Gemini Helium High (#5, 1620.4 Elo)
- [`hydrogen_high.md`](hydrogen_high.md) — Gemini Hydrogen High (#6, 1383.7 Elo)
