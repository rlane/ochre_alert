# Helium High — Timeless Meta-Learning Strategy

> Read this alongside [NOTES.md](NOTES.md). This file holds **durable methodology, verified mechanics, and architectural principles**. Mutable state (commit history, experiment scores, dead ends, current `--ref` baseline, and next-round priorities) lives in [NOTES.md](NOTES.md).

---

## 1. Experimentation Discipline (*Learning to Learn*)

Naive heuristic hill-climbing on small `eval` tables plateaus because single-game `σ ≈ 0.44` gives `N=16` a standard error of `~11%` (95% CI `±22 pts`). To make reliable progress:

1. **Multi-Opponent PFSP Screening (*AlphaStar*, Vinyals et al., *Nature* 2019):**
   - Never optimize against one rival (it creates rock-paper-scissors cycling). Score every meaningful hypothesis on a balanced, paired hard panel covering macro leaders, the reigning champion, and asymmetric exploiters (e.g., flanker and ambush).
   - Use `scripts/arena-worker.sh helium_high ab --ref <base-ref>` to reuse cached baselines and get paired `± SE` and `z`-scores cheaply.
2. **Single-Variable Causal Attribution (*AlphaEvolve / FunSearch / Eureka*):**
   - Before editing, write down: *(a) diagnostic failure signature (`Rear%`, `LOF_BLOCKED%`, `BldFail`, `fac1`, `peak_cr`, `eng_lost`, `Arty`, `Spotter`, or worst-loss `trace`), (b) one isolated mechanism, (c) leading indicator, (d) paired `z`-score decision gate*.
   - Change **one mechanism per A/B**; revert regressions cleanly rather than stacking patches.
3. **Micro Before Macro:**
   - Run `drill` (free) and `trace --interval 120` on worst-loss seeds before modifying combat or macro logic.
4. **Parallel Read-Only Research, Serial Experiments:**
   - `arena-worker.sh` holds a single compute lock. Parallelize **read-only subagents** (exact `rts-sim` verification, architecture audits, bug hunts) while running **isolated paired A/B tests** on the main thread.

---

## 2. Timeless Architectural Principles

- **Spatial & Threat Fields Over Magic Radii** (*Hagelbäck & Johansson 2008; Uriarte & Ontañón 2012*): Drive Engineer danger avoidance, Tank threat-facing (`0.65x` front armor), off-axis flanker detection, and Bayesian unseen-enemy power from a coarse FoW-safe grid (`field.rs`) rather than ad-hoc scalar distances.
- **Match-Aware Overkill Prevention (`nok_nc`):** Track committed volley damage for **slow, high-alpha weapons** (Tanks: `98 dmg`, `2.4s` reload). **Do NOT split Helicopter rocket salvos** — wolfpack air needs concentrated single-target focus fire to burst down enemy Helicopters and Tanks before AA replies.
- **Asymmetric Combat Valuation:** Static unit weights misprice combat. Account for cover multipliers (`0.095x` / `0.078x` vs Tank shells), elevation range bonus, ready-rack burst, and zero-AA matchups (Tank-immune Helicopters).
- **Portfolio Macro Over Hardcoded Waterfalls:**
  - Never leave a high-ROI unit class unused because of rigid `if/else` thresholds.
  - **Air-First vs Mech-First are complementary doctrines:** rushing a Helipad early beats Tank-heavy/slow-AA opponents, whereas Mech-First holds up better against fast counter-air/high-income opponents. Switching late to a Helipad mid-game stalls Tank mass without enough air payoff.
  - **In 2v2, always specialize roles (`Mech + Air`):** pairing a ground Tank/AA anchor with an Air-First partner prevents double-air scrap donation and unshielded production.
- **Keep Code Small & Uncoupled:** Preserve clean module boundaries and short functions (`< 4,500` lines excl. `thoughts.rs` & `*.md`, `< 750`/file).

---

## 3. Verified `rts-sim` Mechanics

Re-verify only if `crates/rts-sim/` changes balance/rules:

- **Tank Reverse & Spread:** Reversing triggers only when `cx.dist <= 12.0 && reverse_error < 0.85 && goal_reverse_error < 0.78`, moving at `0.4x` speed (`2.16 t/s`) while keeping `0.65x` front armor forward. Reversing **does** set `UNIT_FLAG_MOVING` (`+0.028` rad spread). Armor multipliers (`0.65x` / `1.15x` / `1.65x`) apply to `TankShell`, `Bazooka`, and `HeliRocket` (not `ArtilleryShell`).
- **Tank `ready_rack` & LOF:** `4` shells at `2.4s`; empty rack `3.0s`; refills `1` per `3.5s` while `weapon_cd <= 0`. `flies_over_foot = true` (shoots over friendly Infantry/Engineers, not Tanks/buildings or inside the `2.72t` blast zone).
- **Infantry `Fortify` & `Bazooka`:** `TankShell` vs fortified Infantry deals **`0.0952x` (`9.33 dmg`) open** and **`0.0784x` (`7.68 dmg`) in Forest/Crops**. Fortified/garrisoned Infantry skip the `1.5s` `bazooka_wait`, cannot be crushed, and have `is_fixed = true`. **`AttackMove` unpacks Fortified Infantry; `AttackEntity` does not.** Moving spread does not penalize Bazookas.
- **Stealth, Garrisons & `hear()`:** Detect radii — Forest/Garrison: Tank `3.2t`, Inf `6.5t`, Heli `8.0t`; Crops: ground `12.0t`, Heli `18.0t`. `fire_reveal_time = 2.5s`. Any damage clears `HoldFire`. Garrison reach bonus scales `1.05x / 1.10x / 1.15x / 1.20x`. `ObservedNoise` returns exact `(x, z)` for `1.5s` (ground units only).
- **Helicopters:** Airborne Helicopters are hit **only by Bazookas (`bazooka_anti_air`: `34 t/s`, tighter spread, `1.8t` proximity fuze) and Heli rockets**. Rearm `2.5s`; Helipad repair heals `50 HP/s` at `0.18` cost share (`$99` full heal). Crash survivor HP = `35%`.
- **Smoke & Artillery:** Smoke (`$250`, `3.5s` delay) removes live vision forcing `scatter_shroud = 27.0` instead of `8.5`, **but `targeting.rs` does not raycast smoke** — a flanking spotter grants full-range fire through smoke walls.
- **Terrain & Roads:** High ground grants `+2.0t` vision and `+5%` weapon range per tile above `y=1.0`. Road/bridge speed: Tank `1.28x`, foot `1.20x`.

---

## 4. Permanent Guardrails

- Edit **only** `crates/rts-ai/src/competitors/helium_high/`. **Never** read any other competitor's code.
- Strict FoW (`BotObservation` + `hear(&[ObservedNoise])`), **80 APM** (`<= 6` cmds/s burst), and shared `crate::geo` placement/cover helpers.
- Never hand-tune `genome.json`; expose high-leverage trade-offs in `genes.rs` and let `rts-arena evolve` tune them.
- Always build, test, and benchmark through `scripts/arena-worker.sh helium_high ...`.
