# `carbon_med` Clean-Sheet Rewrite: Process & Game-Balance Retrospective

**Audience:** Ochre Alert game designer  
**Subject:** Clean-sheet rewrite of `crates/rts-ai/src/competitors/carbon_med/` (`~4,600` lines, `<= 5,500` cap)  
**Branch / Commit:** `work` @ `12295ef` (8 atomic commits across 15 iterations, ~5 hours wall time)  
**Constraints:** Strict clean-room (read only `crates/rts-sim`, `crates/rts-arena`, and shared `rts-ai` traits — zero reads of other bots, HoF anchors, exploiters, or prior reports), strict Fog of War, and the Arena APM cap (`80` cmds/60s, `6` cmds/1s burst).

---

## 1. Context & Final Scorecard

Starting from a blank directory, `carbon_med` v2 progressed from initial plan scores of **`4.7%` / `42.4%` / `0.2%`** (Iteration 1, `8b1a36c`) to beating `opus_med` on every unseen championship benchmark (`12295ef`) with **`0` Arena APM drops** and **`3 of 3` observably distinct plans** (`rts-arena plans --gate` exit code `0`):

| Unseen Championship Benchmark (`12295ef`) | `carbon_med` | `opus_med` | Margin | Notes |
|---|---:|---:|---:|---|
| **Official 10-entrant League Score (`round:33`)** | **`51.21%`** | `34.79%` | **`+16.42 pts`** | `(mean_tourn + worst_plan) / 2`, `3/3` distinct, `0` drops |
| `round:33` 1v1 Tournament (`72g/bot`) | `51.63%` | `47.71%` | `+3.92%` | `37W-23L-12TO`, `1822.6` Elo; H2H **`63.3%` vs `25.0%`** |
| `round:33` 2v2 Tournament (`72g/bot`) | **`58.00%`** (**#1**) | `28.27%` (#3) | **`+29.74%`** | `41W-11L-20TO`, **`2074.5` Elo**; H2H **`75.0%` vs `25.0%`** |
| `round:33` Mean Tournament Score | **`54.82%`** | `37.99%` | **`+16.83%`** | |
| `round:33` Worst Plan (`144g/plan`) | **`47.61%`** (`ironclad`) | `31.59%` (`gunline`) | **`+16.02%`** | `ironclad 47.6%`, `stormfront 86.8%`, `skyfall 48.0%` |
| Direct H2H `val` 1v1 (`192g`) | **`59.9%`** | `31.9%` | **`+28.0%`** | `114W-61L-17TO`, Edge `12/4`, **`+108.6` Elo** |
| Direct H2H `val` 2v2 (`192g`) | **`63.4%`** | `10.2%` | **`+53.2%`** | `119W-19L-54TO`, Edge `34/13`, **`+318.7` Elo** |
| **Direct H2H `val` Mean (`384g`)** | **`61.65%`** | `21.05%` | **`+40.60%`** | `0` APM drops across all 384 games |

*`round:33` League formula:* `(mean_1v1_2v2_tournament_score_pct + worst_plan_score_pct) / 2.0 - 10.0 * max(0, 3 - different_plans)`. In `round:33`, `opus_med`'s plans scored `gunline 31.6% ± 4.5%`, `siege 58.1% ± 4.9%`, `airstrike 33.7% ± 4.4%` (`3/3` distinct), while `carbon_med`'s scored `ironclad 47.6% ± 4.9%`, `stormfront 86.8% ± 3.3%`, `skyfall 48.0% ± 5.0%` (`3/3` distinct).

---

## 2. High-Level Architecture

The bot is organized as a strict **General / Lieutenant** hierarchy so macro doctrine and tactical micro can evolve independently:

- **Generals** (one per simulation `Plan`) own economy, building mandates, production queues, credit reservations, force allocation, and support adjudication — including **explicitly declining** Lieutenant support requests when credits are earmarked for higher-priority macro (`SupportDecision::DeclinedCreditsReserved`).
- **Lieutenants** hold exclusive unit ownership through `LieutenantRoster`, receive high-level `Directive`s (`Objective`, `Posture`, optional sync tick), propose prioritized `OrderIntent`s, submit `SupportRequest`s upward, and report squad readiness back every tick.

### The 3 Plan-Mapped Generals
| General (`Plan`) | Core Doctrine |
|---|---|
| `IroncladGeneral` (`"ironclad"`) | Opens with a `12–14` forward Infantry vanguard to contest midfield Derricks and garrisons while banking into steady single-`Factory` Tank production, launching wave-latched combined-arms pushes (`>= 2` Tanks) behind stealth spotters and flank raiders. `Factory #2` and a support `Helipad` are built strictly from genuine economic overflow. |
| `StormfrontGeneral` (`"stormfront"`) | Fast dual-`Barracks` Infantry siege seizing garrisons and digging fortified trench rings around enemy production under `` `$250` `` Smoke and `` `$850` `` Artillery, transitioning into a timed `~4:15` `Factory` to crack late stalemates. |
| `SkyfallGeneral` (`"skyfall"`) | Hits an `11–13` Infantry anti-rush floor before racing to dual `Helipad`s, capping Gunships at `5` pre-Factory so Bazookas cannot out-scale them, pairing flank raids and perimeter airlift drops with a `~3:55` `factory_pincer` ground push. |

### The 8 Tactical Lieutenants
- **`PioneerLieutenant`:** Pre-staged/assisted construction, Oil Derrick capture, distinct-pile Scrap salvage, 1-Engineer-per-Tank field repair, splash-safe base repair, and dynamic `death_zones` (`2,200`-tick memory cleared once Visible and enemy-free) with escort checks (`<= 36–42t`) before entering deep Scrap or contested Derricks.
- **`ReconAmbushLieutenant`:** Early wide lateral FoW sweeps uncovering Derricks and spawns, then shifting to `HoldFire` stealth spotters in Forests/Garrisons `14–16t` ahead of the Tank line (bridging `30t` Tank vision to `48t` cannon range) and calling spotter Artillery.
- **`QrfDefenseLieutenant`:** Rapid home and 2v2-ally perimeter defense using garrisons, pre-fortified chokes, `> 22t` chase hysteresis, and emergency live-unit pulls (`ensure_qrf_transferred`) from assault squads.
- **`TrenchSiegeLieutenant`:** Forward Infantry assault juggling garrisons, `32t` cover-retaining `Fortify` trenches, `2.65` anti-Artillery spread, Smoke/Artillery calls, and unfortify cleanup on final buildings.
- **`ArmoredLineLieutenant`:** Single-rank (`depth=1, spacing=1.55`) Tank concave eliminating friendly line-of-fire blocking, `38.5–40.5t` anti-Bazooka standoff, tracked reverse-kiting preserving `0.65x` front armor (with a `retracting_under_fire` guard against `180°` turns under armor fire), and safe Factory dock-repairs.
- **`FlankRaiderLieutenant`:** 1–2 Tank wide-arc detachment closing to `42t` in single rank before firing to exploit `1.65x` rear armor, snipe Engineers, and disrupt Derricks.
- **`GunshipWingLieutenant`:** 8-pocket perimeter AA threat avoidance, Engineer/Derrick raids, rear-arc building strikes, and nose-forward RTB Helipad reloads.
- **`AirliftDropLieutenant`:** 1 transport Helicopter carrying Infantry/Engineers along wide perimeter paths to drop onto far Derricks or behind enemy production.

### 4 Cross-Cutting Systems
1. **`BattlefieldIntel`:** FoW-honest blackboard combining remembered buildings, acoustic inference (`TankShell`, `HeliRocket`, rifle gunfire), friendly-safe Artillery target scoring, and a `12x12` fog base-hunt sweep once known spawn anchors are cleared.
2. **Credit Ledger & Declinable `SupportRequest`s:** Lieutenants request Artillery/Smoke with urgency and estimated value; Generals weigh them against `reserved_credits` and pause continuous production queues via `should_pause_queues_for_artillery` when Artillery is about to come off cooldown with a lucrative target.
3. **Central 80-APM `OrderArbiter`:** Arbitrates 8 priority tiers (`EmergencySurvival` through `Housekeeping`), pre-validates commands (near-zero rejections), applies position/facing/command hysteresis, reserves emergency burst/window APM, and routes `OrderFeedback` back to each Lieutenant.
4. **2v2 Team Coordination:** Deterministic XOR `side_sign` lane-splitting (`±14t` and opposite flank arcs), periodic `MapPing` attack/defense sync, and cross-defense of besieged teammate production.

---

## 3. Process: 15 Iterations of Learning to Play From Scratch

Every structural gain came from pairing hypotheses with simulation physics and micro-level diagnostics — and several intuitive ideas failed badly in testing.

| Checkpoint | Commit | `1v1 mini` vs `opus_med` | `2v2 mini` vs `opus_med` | `ironclad` (`screen`) | `stormfront` (`screen`) | `skyfall` (`screen`) |
|---|---|---:|---:|---:|---:|---:|
| Iter 1 (baseline fixes) | `8b1a36c` | — | — | `4.7%` | `42.4%` | `0.2%` |
| Iter 3 (combined-arms) | `ba3697d` | `21.0%` | `14.7%` | `4.7%` | `46.5%` | `0.1%` |
| Iter 4 (openings + `Helipad #2`) | `da63ea6` | `22.0%` | `17.9%` | `7.8%` | `51.8%` | `16.2%` |
| Iter 6 (cover retention + `I,E,I`) | `a8cb9a5` | `23.8%` | `26.5%` | `9.6%` | `56.1%` | `18.1%` |
| Iter 7 (spread + tank/QRF/macro) | `5105a0e` | `33.8%` | `46.3%` | `18.6%` | `67.7%` | `38.8%` |
| Iter 8 *(reverted: de-clump + Arty choke)* | uncommitted | `29.9%` | `40.8%` | `14.2%` | `62.0%` | `25.3%` |
| Iter 9 *(reverted: passive `0.18` hold)* | uncommitted | `25.3%` | `40.3%` | `9.4%` | `83.1%` | `10.3%` |
| Iter 10 (forward tempo + `$650` fix) | `11b4ffa` | `41.1%` | `38.2%` | `34.5%` | `77.1%` | `34.0%` |
| Iter 11 (`skyfall` cap, Arty hold, flank) | `a5c4145` | `45.7%` | `52.5%` | `20.5%` | `83.1%` | `45.7%` |
| Iter 12 *(reverted: `skyfall` guards + reverse)* | uncommitted | `34.9%` | `46.3%` | `20.4%` | `81.5%` | `27.0%` |
| Iters 13–14 *(reverted: `0.18`/`16t` hold)* | uncommitted | *(gate 3.2%/3.1%)* | *(gate 0.0%)* | `3.1%` gate | — | — |
| **Iter 15 (vanguard + tank reserve + death zones)** | **`12295ef`** | **`45.9%`** vs `37.9%` | **`53.4%`** vs `10.2%` | **`44.1%`** | **`80.2%`** | **`55.2%`** |

### Five Inflection Points (and the Dead Ends That Taught Us)
1. **Instrument first (`bcce0e3`):** Before rewriting the bot, we added `--micro` and `--json-out` to `rts-arena trace` (tracking front/side/rear armor hit shares, `LOF_BLOCKED` time, out-of-vision spotter shots `> 30t`, rejected commands, and deaths by weapon cause). Win/loss alone could not distinguish a bad build order from Tanks shooting each other in the back.
2. **Stop self-sabotage (Iters 1–6):** Fixing an `OrderArbiter` `sent_ticks` freeze, replacing `I,I,I` openings with `I,E,E` (`1v1`) / `I,E,I` (`2v2`), and stopping the **Fortify oscillation trap** drove the first jump. Early `TrenchSiege` logic unfortified squads to micro-reposition under fire, spending `2.0s` packing up and stripping `0.34x` cover — tripling Rifle losses. Retaining cover within `32t` lifted `stormfront` to `56.1%`.
3. **Encode combat physics (Iter 7, `5105a0e`):** Pairing `crates/rts-sim/src/game_vars.toml` with micro telemetry unlocked four simultaneous wins (`2v2` jumped `26.5% -> 46.3%`): `depth=1` Tank concaves (slashing `LOF_BLOCKED` to `3–6%` vs `~20%` for `opus_med`), `38.5–40.5t` standoff outside `31t` Bazooka range, `2.65` Infantry spacing with friendly-safe Artillery targeting, `ensure_qrf_transferred` pulling live defenders instead of waiting on Barracks queues, and `max_queue_len = 2` eliminating dead credit float.
4. **Escape greedy-queue Artillery starvation (Iters 8–11, `a5c4145`):**
   - *Dead end (Iter 8):* Actively "de-clumping" fortified Infantry under fire regressed `1v1` (`33.8% -> 29.9%`), and blocking Artillery whenever `reserved_credits >= 1000` choked strikes from `175` down to `3` per match because Generals almost always hold a `` `$1,400–$2,200` `` building reservation.
   - *Breakthrough (Iter 11):* Even without explicit reservations, continuous `` `$80` ``/4s Infantry and `` `$400` ``/16s Tank queues kept bank balance below `` `$500` ``, starving `` `$850` `` Artillery. Adding `should_pause_queues_for_artillery` (`>= 105s`, cooldown `<= 1s`, `credits >= 520`, target `>= 380` cr) tripled Artillery (`39 -> 115` in `1v1`, `81 -> 292` in `2v2`). Capping `skyfall` at `5` pre-Factory Helis with a `235s` `factory_pincer` lifted `skyfall` `+33.5%` vs `opus_med`.
5. **The `ironclad` fast-Factory crucible (Iters 12–15, `12295ef`):**
   - *Dead end (Iter 12):* Adding extra pre-Helipad safety guards delayed `Helipad #1` from `2:52` to `3:32` and crashed `skyfall` (`45.7% -> 27.0%`); walking Tanks backward inside cannon range spiked rear hits (`13.2% -> 18.6%`). Reverted wholesale.
   - *Biggest failed hypothesis (Iters 13–14):* Trying to match opponents' `~3:10` `Factory` timing by cutting pre-Factory Infantry to `8–9` and holding passively `16t` from home collapsed `ironclad` to **`3.1%` (`0.0%` vs `opus_med`)** even though `Factory #1` finished *faster* (`3:03–3:25`). Passive openings ceded midfield garrisons and Oil Derricks (`3` vs `5`) and got swallowed by `23`-Infantry marches.
   - *Breakthrough (Iter 15, `12295ef`):* Restoring `12–14` forward Infantry vanguard tempo while fixing two real throughput bugs — (1) one `Factory` (`` `$400` ``/`16s` = `25 cr/s`) already saturates a 3-Derrick income (`10 + 12 = 22 cr/s` solo), so freezing `Factory #1` to save `` `$2,200` `` for `Factory #2` starved armor for minutes (made `Factory #2` surplus-only); (2) pre-reserving `` `$400` `` (`"tank_production"`) *before* `Barracks` queues stopped `` `$80` `` Infantry ticks from starving idle Factories — plus ground-filtered crisis recall (Tanks stopped spinning into home buildings chasing Helicopters), latched `wave_active` pushes, `Pioneer` `death_zones`, and `ArmoredLine`'s `retracting_under_fire` guard vaulted `ironclad` **`20.5% -> 44.1%`** (`screen`) / **`47.6%`** (`round:33`) and lifted `skyfall` **`45.7% -> 55.2%`** (`screen`).

---

## 4. What We Learned About Ochre Alert's Game Balance

These findings come strictly from `game_vars.toml`, black-box telemetry across thousands of games, and our controlled ablations.

1. **Early Infantry + Cover + Artillery Is the Apex Doctrine Across the Meta.**  
   `carbon_med#stormfront` scored **`86.8%`** across all 9 `round:33` league opponents (`100%` vs `neon_high`, `hof_r30_opus`, and `hof_r28_neon`; `82.7%` vs `opus_med`) and **`86.9%`** across all 6 exploiters (`93.8%` vs `exp:rush`, `100%` vs `exp:urban`). Similarly, `opus_med#siege` was `opus_med`'s strongest plan by far (`58.1%` vs `31.6%` `gunline` and `33.7%` `airstrike`). Four mechanics compound together:
   - Zero tech dead-time (`Barracks` is `` `$1,200` ``/`25s`, Infantry `` `$80` ``/`4s` vs `Factory` `` `$2,200` ``/`40s`).
   - Omnidirectional threat profile: every `` `$80` `` Infantry carries both a Rifle (`16t`) and a `31t` Bazooka (`68` dmg, anti-armor *and* anti-air).
   - Extreme defensive multipliers against Tanks: `tank_shell_fortified_mult = 0.28` cuts Tank cannon damage (`98`) by **72%** against entrenched Infantry, whereas `artillery_fortified_mult = 0.75` lets `260`-dmg Artillery shells shred those same trenches.
   - Midfield Derrick control (`+4.0 cr/s` solo + `` `$250` `` capture bounty) rewards whichever side claims the map first.  
   *Designer lever:* If you want pure fast-`Factory` openings to compete without a mandatory `12`-Infantry vanguard tax, the cleanest knobs are `buildings.factory.cost`/`build_time`, `cover.tank_shell_fortified_mult`, or `weapons.bazooka` damage/range against `armor_front`.

2. **The `30t` Vision / `31t` Bazooka / `48t` Cannon + Directional Armor + `LOF_BLOCKED` Triad Shines.**  
   Having Tank vision (`30t`) fall just inside Bazooka range (`31t`) while cannon range extends to `48t` creates a thrilling `17t` skill window. Unscreened, clumped Tanks collapse (`20%` `LOF_BLOCKED`, `26–30%` rear hits at `armor_rear = 1.65`), while single-rank concaves paired with `HoldFire` stealth spotters (`detect_radius = 3.2t` for vehicles) and tracked reverse-kiting (`armor_front = 0.65`, a **2.54x** armor ratio vs rear) dominate. Micro genuinely multiplies macro here.

3. **Helicopters Have a Crisp Raiding Sweet Spot (`2–5`) and a Hard Bazooka Saturation Cliff.**  
   Helicopters (`550 cr`, `340 HP`, `10.5` speed, `12` rockets, `2.5s` rearm) excel as flank disruptors and Engineer hunters, but because every Rifleman also fires anti-air Bazookas (`bazooka_anti_air` speed `34t/s`, `68` dmg — 5 hits kill a Heli), pure air masses hit a brutal wall and cannot capture Derricks. Against `exp:gunship` (`1v1 mini`), `carbon_med` shot down **`11.2` enemy Helis/match — `11.0` of them by Bazookas**.

4. **Shared-Pool Artillery (`850 cr`) Creates an Unintended Production-Queue Asymmetry.**  
   Because unit production draws from the same credit pool as off-map calls, a macro player who keeps continuous queues running naturally floats below `500 cr` and silently starves Artillery. Deliberately pausing queues near cooldown `0` tripled Artillery usage and turned `2v2` stalemates decisively — Artillery accounted for **`40–50%`** of Infantry kills in `2v2`. Meanwhile, Infantry spacing (`2.65` vs clumped) shifts Artillery lethality by roughly `3x`.

5. **The "Scrap Bait" Paradox (Engineer Survivability > Raw Scrap Reclaimed).**  
   Opponents routinely collected **`2x–4x` more Scrap** than `carbon_med` and still lost decisively:
   - `val` 2v2: `opus_med` collected `2,956 cr` vs `carbon_med`'s `1,035 cr`, but lost **`28.7` Engineers/match** vs `7.4` (`2,870 cr` in raw Engineer replacement alone, before lost capture/build uptime).
   - `exp:ambush` 2v2: `4,653 cr` Scrap vs `1,137 cr`, **`36.1` Engineers lost** vs `8.3`.
   - `exp:gunship` 2v2: `5,044 cr` Scrap vs `1,726 cr`, **`39.1` Engineers lost** vs `9.5`.  
   Scrap functions effectively as a high-risk trap that punishes unescorted greed rather than free passive income.

6. **2v2 Stalemates and the `<= 25%` Timeout Cap Demand Explicit Closing Tools.**  
   In `round:33` `2v2`, several competitive bots timed out in **`53–65%`** of their matches (`38–47` of `72` games). Splitting lanes (`±14t`), timing Artillery, shifting to building-focused `AllOutSiege`, and running a `12x12` fog base-hunt turned `carbon_med`'s `72.0%` Ahead% into **`41` outright wins** (`20` timeouts, `#1` at `2074.5` Elo).

7. **The League Scoring Formula Defeated Plan Monoculture.**  
   Without weighting `worst_plan` at **50%** of League Score and enforcing observable 8-minute lookalike checks (`>= 2` aspects diverging at `>= 1.0`), any rational competitor would ship three slightly tweaked clones of `stormfront`. Requiring `ironclad`, `stormfront`, and `skyfall` to be genuinely distinct *and* all competitive forced complete mastery of Infantry, Armor, and Air.

---

## 5. Performance Against Specialist Exploiter Bots

### Direct Head-to-Head (`mini`, 64 games each, `12295ef`)
| Matchup | Mode | `carbon_med` Score | Opp Score | W-L-TO (Edge A/B) | Decisive WR | Est Elo Delta | Key Telemetry |
|---|---|---:|---:|---|---:|---:|---|
| `exp:ambush` | 1v1 | **`79.8%`** | `12.8%` | `51-8-5` (`2/3`) | `86.4%` | **`+321.8`** | Arty `175` vs `5`; `3.1` vs `13.4` Eng lost; `LOF 4.9%` vs `16.2%` |
| `exp:ambush` | 2v2 | **`58.0%`** | `9.6%` | `36-6-22` (`15/4`) | `85.7%` | **`+311.3`** | `alpine 78.2%`, `farmland 60.8%`, `urban_desert 35.2%` (`11` TO); `8.3` vs `36.1` Eng lost |
| `exp:gunship` | 1v1 | **`83.3%`** | `9.4%` | `53-6-5` (`3/1`) | `89.8%` | **`+378.4`** | `11.2` enemy Helis killed/g (`11.0` Bazooka); `3.3` vs `16.0` Eng lost |
| `exp:gunship` | 2v2 | **`47.2%`** | `8.5%` | `29-5-30` (`19/8`) | `85.3%` | **`+305.4`** | `alpine 74.4%`, `farmland 40.9%`, `urban_desert 25.8%` (`15` TO); `9.5` vs `39.1` Eng lost |

### Full 6-Exploiter Per-Plan Breakdown (`round:33`, 96 games/plan, 1v1 + 2v2)
| `carbon_med` Plan | All (`SE`) | TOs | Ahead% | `exp:ambush` | `exp:gunship` | `exp:flanker` | `exp:rush` | `exp:urban` | `exp:greed` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`ironclad`** | `55.7% ± 7.0%` | `27` | `69.2%` | `56.3%` | **`75.0%`** | `51.4%` | `25.3%` | `57.2%` | **`69.1%`** |
| **`stormfront`** | **`86.9% ± 4.0%`** | `10` | `92.3%` | **`81.9%`** | **`75.4%`** | **`82.0%`** | **`93.8%`** | **`100.0%`** | **`88.4%`** |
| **`skyfall`** | `47.7% ± 6.9%` | `39` | `67.3%` | `50.5%` | `50.3%` | `50.9%` | `19.6%` | `57.1%` | `58.0%` |
| *Plan Mean* | *`63.4%`* | — | *`76.3%`* | *`62.9%`* | *`66.9%`* | *`61.4%`* | *`46.2%`* | *`71.4%`* | *`71.8%`* |

*Also from official `round:33` tournaments (`72g/bot`):* `carbon_med` beat `exp:ambush` **`75.0%–1.3%`** (`1v1`) and **`50.6%–13.8%`** (`2v2`), and `exp:flanker` **`75.0%–12.6%`** (`1v1`) and **`51.2%–13.9%`** (`2v2`).

**Takeaways from the exploiter suite:**
- **`exp:gunship` & `exp:ambush` collapse against combined-arms discipline:** `QrfDefense` Bazooka transfers neutralize air rushes without over-building static counters, while forward vanguards, `ReconAmbush` spotters, and Artillery clear stealth ambush pockets.
- **`urban_desert` in `2v2` drives timeouts, not losses:** Against both `exp:ambush` (`35.2%`, `11` TO) and `exp:gunship` (`25.8%`, `15` TO), `carbon_med` barely lost (`4` and `2` losses out of `22` games respectively) — dense civilian garrisons and smoke simply stretch `2v2` sieges to the 25-minute timer.
- **`exp:rush` is the sharpest diagnostic confirmation of Balance Takeaway #1:** It is the only exploiter to punish `ironclad` (`25.3%`) and `skyfall` (`19.6%`) — both tech-investing plans — while getting crushed **`93.8%`** by `stormfront`.

---

## 6. Five Lessons on Learning to Play Under Clean-Room & APM Constraints

1. **Build domain micro-telemetry before tuning heuristics.** Adding `rts-arena trace --micro` exposed armor facing errors, `LOF_BLOCKED`, Fortify oscillation, and Artillery starvation immediately — turning guesswork into measurable engineering.
2. **Under an `80`-APM / `6`-burst cap, hysteresis is a combat multiplier.** Every redundant move, unfortify, or facing flip consumes command budget needed for lethal shots and actively throws away `0.34x` cover or `0.65x` front armor.
3. **Tiered validation prevents both slow loops and overfitting.** Fast ~45-second 4-way `screen` gates caught fatal regressions (Iters 13–14's `3.1%` passive-hold collapse) 10x faster than full evaluations, while untouched `val` and `round:33` suites verified true generalization.
4. **Isolate winning doctrines.** Touching `skyfall.rs` during Iteration 12 while solving an `ironclad` problem cost `-18.7%` on `skyfall`; reverting immediately and fixing only the broken doctrine preserved every hard-won gain.
5. **Respect economy flow rates, not building wish-lists.** Comparing credits-per-second consumed by `1` `Factory` (`25 cr/s`) against Derrick income (`22 cr/s` at 3 rigs) immediately explained why saving for an early `Factory #2` starved armor output — a one-line throughput check beat hours of threshold tweaking.
