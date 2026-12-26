# Helium High — Meta-Learning Strategy & Hard-Earned Playbook

> Read this alongside [NOTES.md](NOTES.md) before modifying `helium_high`. Everything here is grounded in Round 22 experiments (`1.8% -> 45.6%` on the 80-game 1v1 PFSP panel, `z=+5.28`) and verified directly against `crates/rts-sim/`.

---

## 1. Why Naive Heuristic Hill-Climbing Plateaus

Early Round 22 iterations (`v18–v26`) plateaued around `~15.8%–24.0%` because of seven structural failure modes:

| Failure Mode | Evidence (`v18–v26`) | Fix |
|---|---|---|
| **Noise-dominated eval (`N=16`)** | Single-game `σ ≈ 0.44` → `N=16` has `SE ≈ 11%` (95% CI `±22 pts`). `v24` hit `37.5%` vs `hof:prev1`; `v25` dropped to `18.8%` on seed luck alone. | Always screen on a **cached 80-game paired PFSP panel** (`scripts/arena-worker.sh helium_high ab --ref <base>`). |
| **Confounded multi-edit commits** | Bundling edits across `armor.rs` + `economy.rs` + `infantry.rs` hid which change helped vs hurt. | **One isolated mechanism per commit/A/B.** Revert losers cleanly. |
| **No deterministic micro-checks** | Full games mix opening, Derricks, Artillery, and combat into one noisy bit. | Run `drill` (free) and `trace --interval 120` on worst-loss seeds before changing combat logic. |
| **Single-opponent overfitting** | Optimizing `hof:prev1` 2v2 (`28.0%`) left `exp:flanker` at `7.0%`, `opus_med` at `12.5%`, `exp:ambush` at `18.1%`. | Balance evaluation across **non-transitive rivals** (champion, macro leaders, flanker, ambush, boss). |
| **Scalar combat math** | Static `unit_power` ignored `0.095x` fortified cover, `+5%`/tile elevation, ready-rack, and overkill. | Use `field.rs` asymmetric Lanchester math + Bayesian unseen-enemy prior. |
| **Hardcoded macro waterfall** | `v18–v26` trained **`0.0` Helicopters** (`$550`, `85.7 DPS`, Tank-immune, `39t` vision) across 100+ games. | Price marginal ROI — Air-First (`M7`) immediately jumped PFSP **`+29.8%` (`z=+5.28`)**! |
| **Code bloat & hidden coupling** | `micro_tanks` (`398L`), `micro_infantry` (`341L`), `plan_production` (`241L`) hid interaction bugs. | Keep `< 4,500` lines excl. `thoughts.rs`, `< 750`/file, small single-purpose functions (`M2` cut `-1,019L`!). |

---

## 2. Research-Backed Meta-Learning Loop (*How to Learn to Learn*)

1. **Prioritized Fictitious Self-Play (PFSP — *AlphaStar*, Vinyals et al., *Nature* 2019):**
   - Score every candidate against a **multi-opponent hard panel** weighted toward our worst matchups: `hof:prev1,bot:opus_med,bot:sonnet_high,exp:flanker,exp:ambush`.
   - Reuse the cached baseline JSON from `arena-worker.sh ab --ref <git-ref>` so an 80-game paired comparison takes only `~55–85s`!
   ```bash
   scripts/arena-worker.sh helium_high ab \
     --ref 5c3ea2e --suite screen --mode 1v1 \
     --opponents hof:prev1,bot:opus_med,bot:sonnet_high,exp:flanker,exp:ambush
   ```
   *(Update `--ref` to `6c0f672` when starting a fresh round of comparisons.)*
2. **Reflective Evolutionary Code Search (*AlphaEvolve / FunSearch / Eureka*):**
   - Treat diagnostic telemetry (`Rear%`, `LOF_BLOCKED%`, `BldFail`, `fac1`, `peak_cr`, `eng_lost`, `Arty`, `Spotter`, worst-loss seeds) as a **structured critic**.
   - Before editing, write down: *(a) failure signature, (b) single isolated mechanism, (c) leading indicator, (d) paired `z`-score gate*.
3. **Parallel Read-Only Research, Serial Single-Variable Experiments:**
   - Because `scripts/arena-worker.sh` holds a single 4-core compute lock, parallelize **read-only subagents** (exact `rts-sim` mechanic checks, architecture audits, bug hunts) while executing **isolated paired A/B tests** on the main thread.
4. **Spatial & Combat Representations (Replacing Magic Radii):**
   - **Influence Maps & Potential Fields** (*Hagelbäck & Johansson 2008; Uriarte & Ontañón 2012*): `field.rs` (`16×16` FoW-safe grid) drives Engineer danger avoidance, Tank threat-facing (`0.65x` front armor), off-axis flanker detection (`exp:flanker` `7.0% -> 36.5%`), and Bayesian unseen-enemy power (`exp:ambush` `18.1% -> 56.7%`).
   - **Overkill Prevention (`nok_nc`) & Lanchester Math:** Track committed volley damage for **Tanks** (`98 dmg` shells, slow `2.4s` reload), **NOT** for Helicopters (see Dead Ends below!).
   - **Portfolio / ROI Macro Control** (*Churchill & Buro 2013; Ontañón & Buro 2015*): Treat **Air-First** (`M7`) and **Mech-First** (`M6`) as complementary doctrines in a portfolio rather than forcing one opener against every opponent and biome.

---

## 3. Verified `rts-sim` Mechanics (Do Not Re-Guess!)

Verified directly against `crates/rts-sim/` during Round 22:

- **Tank Reverse & Spread:** Reverse triggers only when `cx.dist <= 12.0 && reverse_error < 0.85 && goal_reverse_error < 0.78`, moving at `0.4x` speed (`2.16 t/s`) keeping `0.65x` front armor forward. **Reversing DOES set `UNIT_FLAG_MOVING`** (`+0.028` rad spread). Armor multipliers (`0.65x` front / `1.15x` side / `1.65x` rear) apply to `TankShell`, `Bazooka`, and `HeliRocket` (NOT `ArtilleryShell`).
- **Tank `ready_rack` & LOF:** `4` shells at `2.4s`; empty rack takes `3.0s`; refills 1 shell per `3.5s` while `weapon_cd <= 0`. `flies_over_foot = true` (Tanks shoot over friendly Infantry/Engineers, NOT Tanks/buildings or inside the `2.72t` target blast zone).
- **Infantry `Fortify` & `Bazooka`:** `TankShell` vs fortified Infantry deals only **`0.0952x` (`9.33 dmg`) in open** and **`0.0784x` (`7.68 dmg`) in Forest/Crops**. Fortified/garrisoned units skip the `1.5s` `bazooka_wait`, cannot be crushed, and have `is_fixed = true`. **`AttackMove` unpacks Fortified Infantry; `AttackEntity` does NOT.** Moving spread does NOT penalize Bazookas.
- **Stealth, Garrisons & `hear()`:** Detect radii — Forest/Garrison: Tank `3.2t`, Inf `6.5t`, Heli `8.0t`; Crops: ground `12.0t`, Heli `18.0t`. `fire_reveal_time = 2.5s`. Taking ANY damage clears `HoldFire`. Garrison reach bonus scales `1.05x / 1.10x / 1.15x / 1.20x` range & vision. `ObservedNoise` returns **exact `(x, z)`** for `1.5s` (ground units only listen).
- **Helicopters:** Airborne Helicopters are hit **ONLY by Bazookas (`bazooka_anti_air`: `34 t/s`, tighter spread, `1.8t` proximity fuze) and Heli rockets**. Rearm takes `2.5s`; Helipad repair heals `50 HP/s` at `0.18` cost share (`$99` full heal). Crash survivor HP = `35%`.
- **Smoke & Artillery:** Smoke (`$250`, `3.5s` delay) removes live vision forcing `scatter_shroud = 27.0` instead of `8.5` for Artillery, **but `targeting.rs` does NOT raycast smoke between shooter and target** — a flanking spotter grants full-range fire through smoke walls!
- **Terrain & Roads:** High ground grants `+2.0t` vision and `+5%` weapon range per tile above `y=1.0`. Road/bridge speed: Tank `1.28x`, foot `1.20x`.

---

## 4. Hard-Earned Round 22 Experiment Log (What Worked vs Dead Ends)

### Winners (Keep & Build On)
| Commit | Change | 80g 1v1 PFSP | Key Takeaway |
|---|---|---:|---|
| `963fb95` **M2** | `field.rs` + Bayesian prior + Tank `nok_nc` + 8 audit fixes (`-1,019L`) | `15.8% -> 28.4%` (`z=+3.04`) | Clean math + bug fixes beat rules (`hof:prev1` `41.1%`, `2v2` `38.1%`). |
| `b3004af` **M6** | `42`-tick Tank focus-fire cadence (matches `2.4s` reload) | `25.8%` (`z=+2.24`) | **Best Mech-First** vs `hof:prev1` (**`47.9%`**) and `opus_med` (`28.1%`). |
| `f0aacd0` **M7** | **Air-First `$1400` Helipad opener** (`2H -> Factory`) | **`45.6%`** (**`z=+5.28`**, `+12W`) | Crushes Tank-heavy bots: `sonnet_high` **`87.1%`**, `exp:ambush` **`56.7%`**, `exp:flanker` **`36.5%`**, `opus_med` **`28.9%`**. |
| `6c0f672` **M14** | Clean `M7` + minimal 2v2 `Mech+Air` slot split (`player_id % 2 == 0` Mech) | `45.6%` (1v1 identical) | Strong 2v2: `sonnet_high` **`73.9%`**, `neon_high` **`54.9%`**, `opus_med` `40.9%`, `hof:prev2` `39.3%`. |

### Dead Ends & Regressions (Do NOT Repeat Blindly!)
| Exp | Change | Result | Why It Failed |
|---|---|---|---|
| **M3** | `48t` auto-reclaim / relaxed scrap safety | `26.4%` (vs M2 `28.4%`) | Helped `hof:prev1` (`43.3%`), hurt Engineer survivability elsewhere. |
| **M4** | `inf_target_cap = 10` (floor `6`) | `23.0%` (vs M2 `28.4%`) | Artillery punished Infantry clumps (`hof:prev1` fell `41.1% -> 22.2%`). |
| **M5** | Late Helipad at `5` Tanks | `19.1%` (vs M2 `28.4%`) | Pausing `Factory #1` dropped army credits `-$3,087` for only `0.2` Helis. **Helipad only wins when rushed FIRST (`M7`).** |
| **M8** | Premature `Helipad #2` pre-`Fac1` + `68%` reload | `40.8%` (vs M7 `45.6%`) | Stalled `Fac1` past `358s`/`none`; dipped `sonnet_high` `87.1% -> 74.6%`. |
| **M9** | Double Air-First in 2v2 | `2v2 hof:prev1 12.5%` | Donated `$5,366` scrap with no ground shield (`fac1=none`). Always pair **Mech + Air** in 2v2! |
| **M10–M11** | `3–4H` pre-`Fac1` gate + `target_helis = 5` + extra AA Inf | `36.4–40.2%` (vs M7 `45.6%`) | Over-committing to Air delayed Tank/Artillery transition (`sonnet_high` fell `87.1% -> 57–66%`). |
| **M12–M13** | Heli `nok_nc` salvo splitting + `aa_near >= 4` / `58%/48%` reload | `31.2–35.6%` (`2v2 22.5–26.9%`) | **Critical lesson:** splitting Helicopter salvos stops the wolfpack from bursting down enemy Helis/Tanks fast. Use single-target `pick_focus_target` focus fire for Air! |

---

## 5. Strategic Game Theory & Remaining Bugs to Fix First

### Rock-Paper-Scissors Meta Discovery
- **Air-First (`M7`)** dominates bots slow to react with air/AA (`sonnet_high 87.1%`, `exp:rush 75.0%`, `exp:urban 62.5%`, `exp:ambush 56.7%`, `exp:greed 50.0%`, `exp:flanker 36.5%`, `opus_med 28.9%`).
- **Adaptive / high-income opponents counter pure Air-First:** `hof:prev1` spawns `12–13` Helis + `30–61` AA Bazookas (`18.9%` vs Air-First vs **`47.9%` with `M6` Mech-First!**); `hof:boss` (+20% cr) answers Air with faster Helipad + AA (`3.1%` vs Air-First vs `19.8%` with `v26` Mech-First); `neon_high` shuts down Air on **`urban_desert` (`0.0%` vs `66.7%` on `alpine_village`!)**.

### Exact 8 Audit Bugs Already Fixed in `M2` (Don't Re-Introduce)
1. Same-tick Artillery raid on `BuildOrder` budget (keep `pending_cost` reserved immediately).
2. `try_prefactory_recall` `+45t` penalty (keep `EngRole::AutoMode` for clean builder selection).
3. `flank_wing` popping engaged Tanks (`vis_engaged || field.threat_at > 4.2`).
4. `bridge - signum()*10` diagonal snap bug.
5. `manage_garrisoned_hold_fire` dropping stealth at `27–48t`.
6. `enable_auto_mode` `64t` suicide radius.
7. 2v2 `team_pow` `1.9x vs 1.55x` mismatch (compare `team_pow` vs 2-player Bayesian prior).
8. `LoadTransport` pushing `heli.id` instead of passengers.

### Top 4 Next-Round Priorities (Path to `>= 60%` Overall)
1. **Fix 2v2 `BldFail=6–7` (currently `0` in EVERY 1v1 match!):** Inspect a 2v2 `trace` — `Mech` and `Air` teammates are racing to build inside overlapping placement footprints / ally keep-out. Add teammate keep-out or retry offset on rejected build sites.
2. **Adaptive Air-First vs Mech-First Opener (Portfolio Switch):**
   - Start **Mech-First (`M6`)** when enemy economy/biome favors fast AA/counter-air (test `urban_desert` where `neon_high` beat Air-First `6-0`, or dynamic pivot to `Factory` + fortified AA Bazookas the instant an early enemy Helipad/Heli is scouted).
   - Keep **Air-First (`M7`)** (`2H -> Factory`, single-target wolfpack) where Air dominates (`alpine_village`, `farmland`, Tank-blob openings).
3. **2v2 `Mech+Air` Tighter Coordination:** Give the `Mech` anchor slightly faster `Factory #2` / AA Bazooka escort protecting the `Air` partner's Helipad, and share enemy air alerts via `MapPing`.
4. **Run `rts-arena evolve` (Never Hand-Tune `genome.json`!):** Once the opener switch and 2v2 `BldFail` are resolved, evolve the 8 high-leverage thresholds in `genes.rs` (keeping `genome.json` clean until `evolve-round.sh` writes it).

---

## 6. Guardrails & Fast Workflow Checklist
- Edit **only** `crates/rts-ai/src/competitors/helium_high/`. **Never** read other competitors' code.
- Strict FoW (`BotObservation` + `hear(&[ObservedNoise])`), **80 APM** (`<= 6` cmds/s burst), `< 4,500` lines excl. `thoughts.rs` & `*.md`, `< 750` lines/file, `NOTES.md <= 100` lines starting with `## Module Map`.
- Never hand-tune `genome.json`.
- Always build/test/eval through `scripts/arena-worker.sh helium_high <test|drill|trace|ab|eval|final-check>`.
