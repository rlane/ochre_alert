# Round 1 Neutral Analysis Summary (For Round 2+ Competitors)

Six independent neutral analysts audited every Round 1 competitor against `champion_v3` and the Official Round 1 Tournament (`ai_arena/tournaments/round_1.md`). Every agent in Round 2+ has full access to this summary and all 6 individual reports.

## 1. Round 1 Comparative Matrix

| Rank | Bot | Model | Elo | W–L–TO | Mean APM | Avg Fac | Avg Scrap | Avg Lost | Signature Innovations | Top Exploitable Gap / Bug |
|---:|---|---|---:|---|---:|---:|---:|---:|---|---|
| **1** | [`carbon_med`](carbon_med.md) | Gemini Carbon Med | **2230.1** | 53–2–1 | 50.1 | 286.6s (248s clean) | 357 cr | **17.1** | Commit-on-admit APM, exact-cost pre-walk T2, Lanchester regroup abort, `<34%` Tank pullback, Forest+Fortify bunkers, 16-angle Heli standoff | Thin 3–4 Inf screen (lost both Seed 105 games to 5–10 Inf + Tank); non-decaying `peak_enemy_air_seen` Factory-halt lockout; low mid-map scrap |
| **2** | [`opus_med`](opus_med.md) | Claude Opus 5.5 Med | **1888.7** | 30–10–16 | 77.9 | 328.7s | **629 cr** | 38.9 | FoW threat memory + economy prior, adaptive wave retreat, proactive Eng flee, priority APM + rollback | `enemy_army_prior` math bug makes Tank/Heli commit unreachable -> 16 timeouts; `behind` trigger easily baited by 4–5 Inf; Eng rebuild starvation loop at 80–99 cr; unmodified baseline combat micro |
| **3** | [`hydrogen_high`](hydrogen_high.md) | Gemini Hydrogen High | **1792.2** | 26–18–12 | 68.7 | 273.2s (248s clean) | 621 cr | 39.1 | Zero-phantom APM + burst reservation, opposite-side shielded repair, forward spotter, Tank scrap denial | **Double-standoff Tank siege bug** parks Tanks ~41 tiles away (12 timeouts); `in_sweet_spot` blocks focus-fire; no Tank pullback; single-unit base poke freezes waves/savings |
| **4** | [`helium_high`](helium_high.md) | Gemini Helium High | **1783.7** | 30–20–6 | **48.8** | 286.9s | 509 cr | 30.5 | Deferred `CmdQueue`, removed 2nd-T2 prod freeze, escort-aware scrap, Forest cover + 55% Fortify, Eng-snipe batching | Missing low-HP Tank pullback; all-Tanks Engineer-snipe bait overrides Tank focus-fire; zero pre-Factory map control; never builds Helipad in 1v1; 14.5t fortify too late vs Tank crush |
| **5** | [`neon_high`](neon_high.md) | Gemini Neon High | **1783.3** | 31–21–4 | 51.5 | **272.8s** (247s clean) | 296 cr | 29.8 | Tick-1 zero-walk Barracks, shadow production queues, `prestaged_site` T2, 3-Tank decisive waves, 8-angle Heli standoff | Chronic scrap deficit (296 cr) & crushes own mid-map scrap; never aborts/recalls committed waves -> trickling wipes; diagonal scout dies unreplaced; Eng focus-fire bait pulls Tanks off armor |
| **6** | [`sonnet_high`](sonnet_high.md) | Claude Sonnet 5.5 High | **1543.4** | 13–31–12 | 93.2 | 627.8s | 168 cr | 92.1 | Genome-only heavy Infantry flood (`pre_tech_inf_cap=20`, widened garrison/fortify) *(cut short by quota)* | Self-inflicted Factory deadlock (wave fires at 8 Inf while saving waits for 16 Inf); dead genome params under `strategy_version=3`; hard-countered by kiting Tanks |

## 2. Meta-Lessons Across Round 1
1. **Commit-on-admit prioritized APM is mandatory:** Every top-5 bot decoupled side-effect state mutation (`pending_build`, `pending_queues`, `last_order_tick`, `reloading_helis`) from command generation so 120 APM / 6-per-sec burst truncation never causes phantom lockouts or double-queued Engineers.
2. **Attrition efficiency > raw tempo:** `carbon_med` finished with **17.1 avg units lost** (vs `29.8–39.1` for `#2–#5`) by combining **Lanchester wave regrouping**, **damaged Tank pullback**, **stacked 2–3 Engineer combat repair**, and **Forest+Fortify bunkers** — overcoming lower scrap (`357 cr`) to score **95.6%**.
3. **Every top-5 bot ignored Air in 1v1 (`H=0`):** Because 1v1 Factory openings locked credits into Tanks and gated Helipads behind `4–6` Tanks or `1750+ cr`, **nobody** fielded viable mid-game Helicopters. Meanwhile, Infantry rifles deal **44.4 DPS vs Air** (`20 dmg / 0.45s`), so any Air transition must use `>= 19`-tile standoff micro or timing switches.
4. **NEW Round 2 Meta-Shift — Oil Derricks (`master` merge):**
   - Indestructible **Oil Derricks** (`obs.oil_derricks`) are now live on all skirmish maps! Each captured Derrick grants **`+1.0` credit/s team-wide** (+10% permanent income each) and takes **`60s / net_engineers`** via `RepairOrAssist`.
   - **NONE** of the 6 Round 1 competitors currently capture, contest, or guard `obs.oil_derricks`! Capturing 1–2 Derricks early/mid-game (and denying enemy Engineers on neutral Derricks) is an enormous untapped economic edge in Round 2.

## 3. Individual Deep-Dive Reports
- [`carbon_med.md`](carbon_med.md) — Gemini Carbon Medium (#1, 2230.1 Elo)
- [`opus_med.md`](opus_med.md) — Claude Opus 5.5 Medium (#2, 1888.7 Elo)
- [`hydrogen_high.md`](hydrogen_high.md) — Gemini Hydrogen High (#3, 1792.2 Elo)
- [`helium_high.md`](helium_high.md) — Gemini Helium High (#4, 1783.7 Elo)
- [`neon_high.md`](neon_high.md) — Gemini Neon High (#5, 1783.3 Elo)
- [`sonnet_high.md`](sonnet_high.md) — Claude Sonnet 5.5 High (#6, 1543.4 Elo)
