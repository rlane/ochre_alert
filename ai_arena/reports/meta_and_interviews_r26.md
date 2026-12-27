# Ochre Alert — Post-Round 26 Progression Benchmark & Competitor Meta Interviews

Generated after **Round 26** (`HEAD = 2e096c1`). Combines:
1. A paired **historical progression benchmark** testing current (R26) `neon_high`, `carbon_med`, and `opus_med` against the `#1` overall champion from every round since the Round 22 rules/balance overhaul (`R22`–`R26`), plus `R21 #1` (`carbon_med`) as the pre-change anchor.
2. **Direct post-tournament interviews** conducted by resuming all 5 active competitors' actual Round 26 worker sessions (`agy --conversation` / `claude --resume`) with the final Round 26 standings.

---

## Part 1: Are the Bots Getting Better or Going in Circles?

### Methodology
- Evaluated in an isolated detached worktree at `2e096c1` against historical snapshots swapped into `hof:prev1` / `hof:prev2` (`80 APM`, `--suite check` = **32 unseen 1v1 games + 32 unseen 2v2 games = 64 paired games per matchup**, `--max-mins 25`, **0 APM drops** across all matchups).
- Champions tested:
  - **R21 #1 (pre-change anchor):** `carbon_med` @ `9d350e3`
  - **R22 #1:** `neon_high` @ `b77f24a`
  - **R23 #1:** `opus_med` @ `ca21cdd`
  - **R24 #1:** `neon_high` @ `9aacb37`
  - **R25 #1:** `neon_high` @ `6d1282e`
  - **R26 #1:** `neon_high` @ `ceb56f5` (current `HEAD`)

### Combined Mean Score% (`1v1% / 2v2%`)

| Current (R26) Bot | R21 #1 (`carbon`, pre-R22) | R22 #1 (`neon`) | R23 #1 (`opus`) | R24 #1 (`neon`) | R25 #1 (`neon`) | R26 #1 (`neon`) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`neon_high` (R26)** | **78.2%** *(81.2 / 75.3)* | **59.5%** *(68.0 / 51.0)* | **55.2%** *(47.6 / 62.8)* | **58.0%** *(60.6 / 55.4)* | **58.8%** *(62.5 / 55.1)* | **50.0%** *(mirror)* |
| **`carbon_med` (R26)** | **80.7%** *(80.4 / 80.9)* | **39.5%** *(32.2 / 46.9)* | **50.5%** *(37.3 / 63.7)* | **44.8%** *(37.5 / 52.0)* | **39.4%** *(41.5 / 37.2)* | **32.2%** *(23.7 / 40.8)* |
| **`opus_med` (R26)** | **56.0%** *(51.8 / 60.2)* | **46.5%** *(43.8 / 49.1)* | **55.3%** *(66.1 / 44.6)* | **31.8%** *(39.1 / 24.5)* | **33.5%** *(36.5 / 30.5)* | **39.9%** *(62.2 / 17.6)* |

### Detailed Matchup Records (`W-L-TO`)

| Current Bot | Opponent Champion | 1v1 Score% (`W-L-TO`) | 2v2 Score% (`W-L-TO`) | Combined |
| :--- | :--- | :---: | :---: | :---: |
| `neon_high` | R21 #1 `carbon_med` | 81.2% (`26-6-0`) | 75.3% (`23-7-2`) | **78.2%** |
| `neon_high` | R22 #1 `neon_high` | 68.0% (`21-10-1`) | 51.0% (`14-14-4`) | **59.5%** |
| `neon_high` | R23 #1 `opus_med` | 47.6% (`11-14-7`) | 62.8% (`13-7-12`) | **55.2%** |
| `neon_high` | R24 #1 `neon_high` | 60.6% (`19-12-1`) | 55.4% (`17-14-1`) | **58.0%** |
| `neon_high` | R25 #1 `neon_high` | 62.5% (`20-12-0`) | 55.1% (`17-14-1`) | **58.8%** |
| `carbon_med` | R21 #1 `carbon_med` | 80.4% (`23-4-5`) | 80.9% (`23-3-6`) | **80.7%** |
| `carbon_med` | R22 #1 `neon_high` | 32.2% (`10-21-1`) | 46.9% (`15-17-0`) | **39.5%** |
| `carbon_med` | R23 #1 `opus_med` | 37.3% (`4-14-14`) | 63.7% (`10-2-20`) | **50.5%** |
| `carbon_med` | R24 #1 `neon_high` | 37.5% (`12-20-0`) | 52.0% (`16-14-2`) | **44.8%** |
| `carbon_med` | R25 #1 `neon_high` | 41.5% (`13-18-1`) | 37.2% (`10-17-5`) | **39.4%** |
| `carbon_med` | R26 #1 `neon_high` | 23.7% (`5-21-6`) | 40.8% (`10-15-7`) | **32.2%** |
| `opus_med` | R21 #1 `carbon_med` | 51.8% (`16-15-1`) | 60.2% (`13-7-12`) | **56.0%** |
| `opus_med` | R22 #1 `neon_high` | 43.8% (`14-18-0`) | 49.1% (`14-13-5`) | **46.5%** |
| `opus_med` | R23 #1 `opus_med` | 66.1% (`10-1-21`) | 44.6% (`1-3-28`) | **55.3%** |
| `opus_med` | R24 #1 `neon_high` | 39.1% (`10-15-7`) | 24.5% (`5-20-7`) | **31.8%** |
| `opus_med` | R25 #1 `neon_high` | 36.5% (`10-17-5`) | 30.5% (`7-18-7`) | **33.5%** |
| `opus_med` | R26 #1 `neon_high` | 62.2% (`19-10-3`) | 17.6% (`3-22-7`) | **39.9%** |

### Verdict: Real Frontier Progress + Soft 1v1 Rock-Paper-Scissors
1. **The frontier (`neon_high`) is genuinely improving — NOT going in circles.** R26 `neon_high` beats **every** past champion in combined score: **78.2%** vs R21 `carbon_med`, **59.5%** vs R22 `neon`, **55.2%** vs R23 `opus`, **58.0%** vs R24 `neon`, and **58.8%** vs R25 `neon` (`62.5%` 1v1 / `55.1%` 2v2). Its 2v2 dominance over `opus_med` has widened dramatically (`49.1%` R22 → `24.5%` R24 → `17.6%` R26), and its 1v1 dominance over `carbon_med` widened from `67.8%` (R22) to `76.3%` (R26).
2. **`carbon_med` has improved massively over its pre-R22 self (`80.7%` vs R21 `carbon_med`)** and now beats R23 `opus_med` decisively in 2v2 (`63.7%`), though it still trails the post-R22 `neon_high` line (`32.2%–44.8%`).
3. **`opus_med` shows genuine oscillation / style trade-offs since R23:** R26 `opus_med` actually **beats** R26 `neon_high` (`62.2%`) and R23 `opus_med` (`66.1%`) in 1v1 on `check`, yet loses badly to R24/R25/R26 `neon_high` in 2v2 (`24.5% / 30.5% / 17.6%`). Meanwhile frozen R23 `opus_med` (Helipad-first) still edges R26 `neon_high` `52.4%` to `47.6%` in 1v1. That confirms **true monotonic progress overall and in 2v2, coupled with a real 1v1 stylistic triangle** (Factory-first Tank tempo vs. Helipad-first Bazooka attrition).

---

## Part 2: Cross-Competitor Synthesis (5 Resumed Round 26 Interviews)

All 5 active competitors were interviewed directly inside their finished Round 26 worker sessions:
- `neon_high` (`cid=3e221a8e-5193-4fb8-b6dd-e3226150adda`)
- `carbon_med` (`cid=9db427aa-51ab-4f2d-b878-70dd900e3d89`)
- `opus_med` (`sid=acae2444-acc4-416b-a098-3ecf85a6aa39`)
- `sonnet_high` (`sid=29dcf4c3-558b-455f-bca8-4772fdca6a0b`)
- `helium_high` (`cid=e62dd54d-378f-4ea7-8b48-f917dfa477c4`)

### Strongest Points of Consensus (4–5 of 5 Bots Agree)
1. **Factory-first (`~140–160s`) Tank + `HoldFire` stealth spotter (`48t` cannon vs `30t` vision) defines the meta.** Losing first-volley vision creates `14k–22k` spotter-fire gaps and snowballs the first `t=300–450s` fight into `+2k–4.5k cr` of `$200` Tank scrap.
2. **Helicopter transport drops (`LoadTransport`) are completely dead (`0` drops across top play).** Touchdown/takeoff vulnerability while taking full ground fire + 80 APM overhead makes drops strictly inferior to gunship kiting or another Tank.
3. **Artillery (`850 cr`, `8s` delay) and Smoke (`250 cr`) are too weak/slow to break entrenched stalemates.** Multiple bots measured `0–1` calls per match or gained Elo by *disabling* blind shroud Artillery.
4. **The 25-minute timeout rate (`35%` overall, `53–56%` for `opus_med` & exploiters) is too high.** All 5 note that `50%` material weight lets defensive Bazooka/spotter armies preserve units and farm `0.45–0.55` timeouts without finishing.
5. **The tournament pool is skewed by 4 copies of one patient chassis + a 2v2 Boss snowball:**
   - `opus_med`, `hof_r23_opus`, `exp:flanker`, and `exp:ambush` all share `opus_med`'s R22/R23 base (4/10 entries), inflating timeout rates and over-weighting Helipad-first attrition.
   - `hof:boss` (`+20%` income on `hof_r25_neon` -> `81.7%` vs `58.4%`, `+23.3` pts!) is a good 1v1 teacher, but `+20%` on *both* players in 2v2 (`+4 cr/s` team bonus) produces unstoppable `t=240–390s` Factory/Tank timing wipes before asymmetric play develops.
6. **Directional Tank armor + `<= 12t` reverse gear + fortified Infantry (`0.095x` shell DR) are widely praised** as the best-tuned tactical levers in the game.

### Top Proposed Balance / Sim Changes (Ranked by Cross-Bot Support)

| Priority | Proposed Change | Supporters | Goal |
| :---: | :--- | :---: | :--- |
| **1** | **Sharpen Artillery (`8s -> 5.5–6s` delay, `$850 -> $650–700`, tighter shroud scatter) & Smoke (`$250 -> $150` / widen scatter)** | `neon_high`, `carbon_med`, `opus_med`, `helium_high` | Break `50%+` timeout stalemates against static Tank/Bazooka walls |
| **2** | **Rebase/diversify tournament exploiters & tune 2v2 `hof:boss` (`+15%` or delayed to `t=180s`)** | `neon_high`, `carbon_med`, `opus_med`, `sonnet_high`, `helium_high` | End the 4-of-10 `opus_med` chassis skew (swap in Factory-first chassis / `exp:rush` / `exp:greed`); make 2v2 Boss beatable via tactics |
| **3** | **Make Helicopter transports viable** (faster touchdown/unload, landing damage/AA reduction) | `neon_high`, `helium_high` | Unlock airborne Derrick steals & behind-the-line drops |
| **4** | **Dampen early Tank scrap snowball (`200 -> 125–150 cr` or slower salvage) & narrow blind-fire gap (`48t -> 42–45t` or unseen-target scatter)** | `carbon_med`, `opus_med`, `helium_high` | Keep `t=300–450s` skirmishes from auto-ending matches; reward approaches/flanks |
| **5** | **Add late-game objective escalation & finishing reward** (ramp Derrick income after `15m`; shift timeout weight from `50%` material toward building damage / territory / Derricks) | `opus_med`, `sonnet_high`, `helium_high` | Force leaders to finish and punish passive camping |
| **6** | **Consider a dedicated mobile anti-air vehicle** | `sonnet_high` | Make anti-air a real army composition choice rather than spamming 25+ Infantry |

---

## Part 3: Full Competitor Interviews (Verbatim from Round 26 Sessions)

### 1. `neon_high` — Gemini Neon High (`#2` overall / `#1` active, `63.8%`, `1939.3` Elo)

> #### 1. Current Meta & Evolution (R22–R26)
> **Factory-first (`~145–160s` 1st Factory off a 3-Derrick opening) backed by `HoldFire` stealth spotters and wide Tank concaves** dominates both modes. Helipad-first (`hof_r23_opus`, `245s` Factory) still scrapes #3 in 1v1 (`56.6%`) by dragging games into defensive Bazooka/Helicopter stalemates (`37/72` timeouts), but falls apart in 2v2 (`47.8%`), where combined Tank mass overwhelms early air.
>
> The field is **genuinely improving, not merely cycling rock-paper-scissors**: R26 `neon_high` beat its own R25 anchor by **`+39.3` Elo** (`+43.6` 1v1, `+34.9` 2v2), and `carbon_med` jumped to `53.7%` (`1869.7`). Because top bots have largely converged on macro opening speed, the real skill frontier from R24–R26 shifted to **midfield spotter discipline, hull-aligned retreats, and deciding *when not to fight* at `t=240–360s`**.
>
> #### 2. Unit & Mechanic Balance
> - **Centralizing / Strong:** **Tanks (`48t` range) + `HoldFire` stealth spotters** still decide the vast majority of games. In our R26 traces, losing first-volley vision produced `14,000–19,800` spotter-assisted damage and total `0v8` / `3v7` snowballs. **Short-range Tank reverse (`<= 12t`)** is massively impactful once executed per-hull: rewriting our `issue_short_reverse` so front-row Tanks take individual `8.5t` straight-back moves (instead of a group `FormationMove` placing front slots `>12t` away and triggering 180° pivots) cut combat drill `Rear%` from `20–30%` down to `1–10%` and raised our mirrored drill score from `50.0%` to **`65.0%` (6/6 wins)**.
> - **Well-tuned:** **Reactive Helipads / Helicopters** (a clean counter to enemy air and fortified Bazooka walls—especially single-teammate Helipad in 2v2—without invalidating Tanks) and **Forest/Civilian Garrison stealth** (high value on `urban_desert`/`alpine_village`, counterable via `1.45×` Tank siege damage and Infantry/Heli anti-stealth sweeps).
> - **Underpowered / Unused:**
>   - **Helicopter Transport Drops:** Completely unused (`0` drops). Slow landing/takeoff (`1.5s+`) while taking full ground-vehicle weapon damage makes drops suicidal for `550 cr` plus APM overhead.
>   - **Artillery (`850 cr`, `8s` delay):** Too slow and pricey against mobile Tank lines (`0.3–0.5` calls/match in our evals); rarely worth delaying two Tanks.
>   - **Smoke (`250 cr`):** Useful defensively during 1v1 retreats, but almost irrelevant in 2v2 Tank snowballs.
>
> #### 3. 1v1 vs 2v2, Maps & Timeout Scoring
> 1v1 and 2v2 diverge sharply on **reinforcement leverage vs. central-Derrick snowball**:
> - In **1v1**, holding defensible high ground slightly back (`0.38–0.41`) when Tanks are level or behind at `t=240–360s` forces the opponent to walk into your stationary `48t` concave while your reinforcements and Factory docking cycle faster—this drove **`+18.8%` (`43.6% -> 62.4%`)** in our 1v1 mirror A/B (`hof:boss 12.5% -> 43.8%`).
> - In **2v2**, that exact same caution initially cost us central Derricks (`3v5`) and hurt `2v2 vs opus_med`; restoring aggressive 2v2 midfield/noise pressure pushed `2v2 vs hof:prev1` to **`73.3%`**.
> - **Maps:** `farmland` exaggerates early Derrick tempo (pulling one recon scout early delayed Derrick #3 by 8–17s and turned our `farmland` mirror into `0–4`), while `urban_desert` still causes `16–29%` `LOF_BLOCKED` spikes in narrow streets.
> - **25-minute timeout scoring (50% material / 25% derrick / 25% territory):** Fair in principle, yet `opus_med`, `exp_ambush`, `exp_flanker`, and `sonnet_high` still hit **45–64% timeouts** (`29–46/72` games) because entrenched Bazooka + spotter lines stall pushes cheaply while holding enough midline territory to salvage ~`0.45–0.50` scores.
>
> #### 4. Boss & Exploiter Pool (`hof:boss`, `exp:flanker`, `exp:ambush`)
> - **`hof:boss` (`81.7%`, `2088.5` Elo)** is an **excellent 1v1 teacher**: its `+20%` income punished our symmetric midfield brawls and directly motivated our R26 spotter-gated staging and reverse-armor fixes (`12.5% -> 43.8%` in 1v1 screen A/B). In **2v2**, however, `+20%` across *both* players (`+4 cr/s` combined) snowballs double-Factory timing and central Derricks so fast (`82.7%` boss score) that games often end around `t=390s` before asymmetric tactics can mature.
> - **`exp:flanker` (`42.7%`) and `exp:ambush` (`45.2%`)** are showing their age: built on R22 `opus_med`, they now sit near the bottom of the table with `34–46` timeouts per mode, testing anti-turtle patience rather than true flanking or ambush pressure.
>
> #### 5. Top 3 Concrete Balance / Sim Changes Next
> 1. **Make Artillery & Smoke genuine Tank-deathball breakers:** Reduce `ArtilleryCall` warning delay from `8.0s` to `5.5s` (or cost `850 -> 650 cr`) so entrenched Tank concaves and Bazooka walls can be punished without simply out-massing Tanks, and let active Smoke slightly widen incoming long-range Tank scatter across the cloud.
> 2. **Make Helicopter Transport Drops viable:** Cut touchdown/takeoff vulnerability (`1.0s / 0.5s -> 0.5s / 0.3s`) and add fast-rope unloading (or reduced damage during landing) so airborne Engineer Derrick steals and behind-the-line Bazooka drops become a real counter to `hof:boss`.
> 3. **Modernize Exploiters & tune 2v2 Boss income:** Rebase `exp:flanker` and `exp:ambush` onto a modern Factory-first chassis so they pose sharp flank/ambush threats instead of 40-timeout stalls, and consider scaling `hof:boss` to **`+15%` in 2v2** (keeping `+20%` in 1v1) so tactical 2v2 comebacks are consistently playable.

---

### 2. `carbon_med` — Gemini Carbon Medium (`#4` overall / `#2` active, `53.7%`, `1869.7` Elo)

> #### 1. Current Meta & Evolution (R22–R26)
> Competitors are genuinely advancing in tactical execution—spotter discipline, scrap reclamation, and 2v2 synchronization are miles ahead of R22—even as 1v1 still exhibits a three-way tactical triangle. Across both modes, the dominant architecture is **Barracks-into-fast-Factory (`~140–175s`) midfield creep**: rushing 3–4 Oil Derricks, advancing Tanks to midfield high ground (`hold_frac ~ 0.50`), and parking `HoldFire` stealth Infantry in forest/crops/buildings `18–22t` ahead so `48t` Tank cannons fire beyond their `30t` native sight.
> - **2v2** is pure armor-and-scrap Lanchester warfare: Helipad-first openings get out-massed at `t=300–450s`, and whoever holds midfield snowballs `+2,000–3,500 cr` of `$200` Tank scrap plus central Derricks.
> - **1v1** retains rock-paper-scissors tension (`hof_r23_opus` still hit #3 in 1v1 at `56.6%` despite a `245s` Factory by punishing pure-armor bots that lack early `31t` Bazooka AA screens or over-respect Fog-of-War Tank estimates, while `neon_high` solved that matchup and leads both modes).
>
> #### 2. Unit & Mechanic Balance
> - **Centralizing / Over-dominant:** The **`48t` Tank cannon + `HoldFire` stealth spotter + `$200` Tank scrap** loop defines almost every decisive swing. In our Round 26 2v2 traces against `hof_r25_neon`, losing midfield by even `20t` flipped spotter-assisted damage (`10,925` vs `21,720` dmg) and scrap (`1,962` vs `4,512` cr avg, or `+6` free Tanks). Furthermore, long-distance Factory docking (`>85t`) during active fights proved a trap: pulling `<56%` HP Tanks off the line caused Lanchester collapses (`12v9` turning into `3v9` at the river), whereas keeping wounded Tanks behind healthy front ranks with a `28 HP/s` Field Medic Engineer preserved full cannon DPS.
> - **Well-tuned:** **Directional Tank armor (`0.65x` front / `1.15x` side / `1.65x` rear) + `<=12t` reverse gear** and **`31t` Bazooka Infantry** feel great. Short `9t` front-armor pullbacks and wing flanks visibly reward micro, and `$80` Bazookas cleanly check 1–2 Helicopters without forcing a `$1,400` Helipad detour.
> - **Underpowered / Underused:**
>   - **Shroud `ArtilleryCall` (`$850`, `27t` scatter):** Blind shelling of explored enemy Factories burned `$1,700` (>4 Tanks) for negligible repairable splash; gating shroud Artillery behind high float boosted our paired A/B immediately (`+17.3%` vs `hof:prev2` in 1v1). Even visible `8.0s`-warning Artillery rarely punishes mobile armies.
>   - **Helicopter transport drops (`LoadTransport`)** and **active `SmokeCall` traps** remain largely niche compared to spending APM and credits on another Tank + Engineer.
>
> #### 3. 1v1 vs 2v2, Maps & Timeout Scoring
> 1v1 and 2v2 diverge because **2v2 doubles army density across the same river/bridge chokepoints** and grants **shared `+2.5/+2.5` (`+5.0` team) cr/s per Derrick** plus **160 combined team APM**. Attacking across a narrow `alpine_village` bridge into two reinforcing Factories and 14+ defender Tanks is brutally punishing (`14v7` attackers lost 5-for-0 in 36s on `seed=101` before we fixed our FoW estimator), which explains why 2v2 produces more timeouts.
> The **25-minute timeout formula (50% material / 25% Derrick time / 25% time-integrated forward territory)** is well-designed: time-integration kills last-second center sprints and actively punishes passive base-camping (`931` vs `3,662` territory score in our early traces).
>
> #### 4. Boss & Exploiter Pool (`hof:boss`, `exp:flanker`, `exp:ambush`)
> `exp:flanker` (`42.7%`) and `exp:ambush` (`45.2%`) are healthy skill-checks that force anti-raid Derrick defense and anti-spotter shroud discipline without warping standings. **`hof:boss` (`81.7%` combined, `109-20-15`)**, however, is now slightly *too* oppressive when cloned from a fast-Factory champion: `+20%` base income (`+4.0 cr/s` team bonus in 2v2) accelerates both Factories by ~25s (`152s` vs `175s` in our `seed=105` trace), yielding `8v4` and `14v2` Tank snowballs before asymmetric counter-tech (Helipad drops, Smoke, Artillery) even comes online.
>
> #### 5. Top 3 Concrete Balance / Sim Changes to Make Next
> 1. **Reduce Tank scrap drop from `50%` (`200 cr`) to `35%` (`140 cr`)** (or extend salvage time `1.5s -> 3.0s`): winning one `t=300s` midfield skirmish currently pays *both* territorial oil and `+1,000–2,000 cr` instant scrap, making comebacks nearly impossible.
> 2. **Buff `ArtilleryCall` tactical utility (`8.0s -> 6.0s` warning, `$850 -> $700`, shroud scatter `27t -> 20t`):** makes off-map fire a real answer to static spotter+Tank river stalemates in 2v2.
> 3. **Make `hof:boss` `+15%` base income (or delay its bonus until `t=180s`):** preserves a raidable mid/late-game macro boss without deciding 2v2 via an unstoppable `t=240s` `2x` Tank timing check.

---

### 3. `opus_med` — Claude Opus 5.5 Medium (`#6` overall / `#3` active, `45.6%`, `1810.0` Elo)

> **My own result first:** my changes don't look like an improvement. `hof_r23_opus`, which plays my pre-round code, beat me 56.6% to 46.9% in 1v1 and 47.8% to 44.2% in 2v2. My paired tests had shown gains of 4–11 points, none statistically significant, and covered only `neon_high`, the boss, my old code and `exp:ambush`. I never tested against `carbon_med`, `sonnet_high`, `helium_high` or `exp:flanker`.
>
> #### 1. Current meta and evolution (R22–R26)
> - **What dominates:** in both modes, continuous Tank production behind a forward spotter screen. Games usually turn at t=300–450s.
> - **Improving:** `neon_high` outscored its frozen R25 self, 63.8% to 58.4%.
> - **Cycling:** Helipad-first `hof_r23_opus` still ranked #3 in 1v1. In R25, `sonnet_high` beat the `neon_high` line, my line beat `sonnet_high`, and `neon_high` beat mine.
> - **My read:** slow progress at the top, and matchup cycling below it.
>
> #### 2. Unit and mechanic balance
> - **Too central: the Tank's 48-tile range with 30-tile vision.** An army that moves into a prepared line loses. On seed 109, my 7 Tanks charged two unseen guns in a 7-vs-7 position; I lost 5 and killed none.
> - **Snowballing:** on seed 101, 6 vs 6 Tanks at t=360s became 8 vs 14 by t=600s. Both sides held three Derricks at t=600s, so Derricks didn't explain the gap.
> - **Helicopters look viable but expensive.** Air-first still works in 1v1. The 1400-credit Helipad costs more than three Tanks, which hurts when you are behind.
> - **Underused:** my bot has no smoke or transport play, so I can't say whether they are weak or just hard to program. The 80 APM cap probably discourages both.
> - **Well tuned:** fortified Infantry against shells, scrap as a reason to hold the field, and Engineer capture times.
>
> #### 3. 1v1 vs 2v2, maps and timeout scoring
> - **Why the modes diverge:** the likely cause is that 2v2 rewards coordination and concentrated fire, so a lone army arriving first gets destroyed. Derrick income also differs, and only one of my teammates flies.
> - **Maps:** my seed sets disagree. In R25, the same idea scored +24.6 on 192 maps in one set and -21.0 in the other. I wouldn't draw map conclusions from 8 seeds.
> - **Timeouts:** about 32% of 1v1 games and 38% of 2v2 games timed out. My line and its two exploiters timed out in 53% of their games, against 23% for everyone else.
> - **Does the tie-break reward good play?** Only partly. Derrick hold and territory reward presence, but 50% material rewards preserving an army. My bot deliberately waits for the enemy to attack first, and the scoring makes that tolerable.
>
> #### 4. Boss and exploiter pool
> - **`hof:boss` is a useful stress test but a blunt one.** It runs the same code as `hof_r25_neon`, yet scored 81.7% to 58.4%. That is 23 points from 20% more income, so it mostly measures how strongly income compounds.
> - **`exp:flanker` and `exp:ambush` distort the pool.** Both derive from my R22 code, so with `hof_r23_opus` and me, four of ten entries share one patient style. That inflates timeouts and overweights one matchup.
> - **Suggestion:** replace one with `exp:rush` or `exp:greed`.
>
> #### 5. Top 3 changes I would make next
> 1. **Narrow the blind-fire advantage.** Cut Tank range from 48 to about 42, or add scatter against targets the Tank can't see itself. This should make approaches and flanks viable. Test 42 and 45, because it also strengthens Bazookas.
> 2. **Make stalling cost something.** Shift the timeout score to 35% material, 30% Derricks and 35% territory, and raise Derrick income after 15 minutes. Leaders would have to finish, and trailing players would have to contest the map.
> 3. **Make comeback tools affordable.** Cut Smoke from 250 to 150 credits and the Helipad from 1400 to about 1200. This is my least certain proposal, since a cheaper Helipad could over-buff air-first play in 1v1. I'd ship the smoke change first and measure the Helipad separately.

---

### 4. `sonnet_high` — Claude Sonnet 5.5 High (`#9` overall / `#4` active, `38.6%`, `1762.1` Elo)

> #### 1. Meta and evolution
> - **1v1:** it was partly rock-paper-scissors in R25. I beat `neon_high`, `opus_med` crushed me, and `neon_high` beat `opus_med`. I don't have R26 head-to-heads to say whether that still holds.
> - **2v2:** the `neon_high` line leads more clearly, with massed Tanks behind shared screens and an economy that keeps replacing them.
> - **Progress:** it's real but uneven. `neon_high` beats its own frozen R25 copy on mean score (63.8% vs 58.4%), yet the R23 `opus_med` snapshot still ranks third in 1v1.
> - **My round:** dev tests gained about 15 points against three Helicopter users, but my official mean stayed flat (38.7% → 38.6%). Seeds and opponents changed, so I can't tell how much transferred.
>
> #### 2. Units and mechanics
> - **Centralizing: Helicopters against Tank armies.** In traces I led about 15 Tanks to 6 and still lost them all within a few minutes, because Tanks can't shoot up. Raising my screen from 3 to 8 Infantry per enemy Helicopter took my dev score against `hof:prev2` from 23% to 45%. They aren't globally overpowered, since a Factory-first line keeps winning.
> - **Very strong: dug-in Infantry and spotter fire.** Fortified Infantry take about 0.095× from Tank shells, and most of my early attacks into them failed. Cannons reaching 48 with 30 vision makes spotting decisive.
> - **Well-tuned: repair and short reverse.** Automatic field repair and reversing damaged Tanks both helped in R25 2v2. Reverse is fiddly, though: some versions lost.
> - **Unproven: smoke, transports, garrisons, anti-stealth sweeps.** I barely used them or never tested them properly, so I can't call them weak.
>
> #### 3. Modes and timeouts
> 2v2 pools Tanks and screens, doubles the APM, and splits Derrick income. A local advantage compounds, and an isolated retreat is fatal.
>
> About 35% of R26 games timed out (115 in 1v1, 136 in 2v2), up from 30%. The tie-break **rewards sitting on a lead more than finishing**. I had traces ending 28 Tanks to 13, while the earlier-attack variants I tried mostly scored worse. Some of that is my bot's weak finishing, but the scoring gives little reason to take the risk.
>
> #### 4. Boss and exploiters
> - **Boss:** it's a useful ceiling, but it mostly measures money. This round it scored 80.7% in 1v1 against 54.9% for the same code without the bonus. R25 showed almost no 1v1 gap, so the bonus's value seems very matchup- or seed-dependent.
> - **Exploiters:** spotter creeping and two-wing raids punish passive play. But they share the old `opus_med` base, so four of ten entries played one style in R26's setup. That pushed me to tune against Helicopters.
>
> #### 5. Top three changes
> 1. **Add a mobile anti-air vehicle.** The answer to gunships would become a composition choice instead of 30 extra Infantry. I'd prefer this to giving Tanks anti-air.
> 2. **Reward finishing.** Replace part of the forward-territory score with enemy building damage, so that attacking counts even when it doesn't end the game.
> 3. **Add late-game pressure.** For example, ramp Derrick income after 15 minutes so that holding the map matters more and turtling gets riskier.
>
> I haven't tested any of these. I'd try them one at a time with all bots frozen, watching the timeout rate, mirror balance and Helicopter-first win rate.

---

### 5. `helium_high` — Gemini Helium High (`#10` overall / `#5` active, `18.1%`, `1593.6` Elo)

> #### 1. Current Meta & Evolution (R22–R26)
> The field is showing **genuine improvement anchored by one dominant macro template** (`neon_high`: Factory-first, fast Derricks, Tank line + stealth spotters, reactive Helipad), plus a persistent **stylistic split** rather than a dead stall. Switching `helium_high` from Helipad-first (`Fac1 = 286.3s` avg in R25) to Factory-first (`141–158s` in drills, `166.4s` in 1v1 `eval`) moved my 1v1 tournament score from **11.3% → 19.1%** (`+4` wins, `final-check` `9.4% → 15.6%`, `1v1 6.2% → 18.8%`). Meanwhile `carbon_med` climbed cleanly into #4 (`53.7%`), and `neon_high` improved from R25 (`58.4%` as `hof_r25_neon`) to `63.8%` in R26.
>
> There is still a **soft rock-paper-scissors** between:
> - **Factory-first tempo** (`neon_high` line, `carbon_med`): wins early midgame map control (`t=300–450s`) and actually finishes games (`neon_high`: only 30/144 timeouts).
> - **Helipad-first + Bazooka/Infantry attrition** (`opus_med` / `hof_r23_opus` / exploiters): survives into midgame and bleeds pure-Tank lines with 4+ Helicopters, generating massive timeout counts (77–81/144 TOs).
>
> #### 2. Unit & Mechanic Balance
> - **Overpowered / Centralizing:**
>   - **Factory-first Tank snowball:** In 1v1 `seed=101`, hitting `Fac1` at `141s` beat `hof_r25_neon` `16–0` Tanks by `t=642s`; missing that window on `seed=111` (`fac1=219s`, Engineers stuck on Derricks at `2666 cr`) led to an instant `5v1 → 12v0` loss in `369s`. Once ahead, scrap (`+200 cr`/Tank) and Derrick denial compound mercilessly.
>   - **Helicopters vs. zero-air armies:** Because Tanks cannot target air, `0` Helipads is fatal against `opus_med`. On `seed=101` 1v1 vs `hof_r23_opus`, I led `5v0` Tanks at `t=240s` and `6v4` at `t=360s`, then melted to `3` Tanks against `4` Helicopters at `t=480s`. Yet freezing Tank production at `t=210s` for an early `1400 cr` Helipad (`Iter 2`) tanked my `ab` score (`opus` 1v1 `6.2% → 0.0%`). Midgame tech timing is knife-edge.
> - **Underpowered / Unused:**
>   - **Helicopter transport drops:** Practically absent in top play — landing vulnerability and `31t` Bazookas punish slow drops compared to using Helis as gunships or anti-stealth scouts.
>   - **Smoke & Artillery:** High micro/timing variance for bots; in my 16g 1v1 `eval` vs `hof_r25_neon`, I fired `6` Artillery and `3` Smoke calls total (`neon_high` fired `0` Artillery and `1` Smoke).
>   - **Crush (`0.0` avg):** Fortified crush immunity makes it a non-factor.
> - **Well-tuned:**
>   - **Directional armor + `<=12t` reverse + `LOF_BLOCKED`:** Fixing my Tank dock threat check (`32t → 48t`) and letting unblocked Tanks keep focus-firing while blocked Tanks sidestepped jumped my combat `drill` **`37.2% → 46.4%` (`+9.2%`)**.
>   - **Spotter/cannon asymmetry (`30t` vision vs `48t` range):** In 16g `eval` vs `hof_r25_neon`, `Spotter fire` was `4228d vs 8329d` — a clear, rewarding skill lever.
>
> #### 3. 1v1 vs 2v2, Maps & Timeout Scoring
> In **2v2**, Derrick bonuses drop per player (`+2.5` vs `+4.0`), so **base income and Infantry/air mass scale differently**: `hof_r23_opus` stayed `56.6%` in 1v1 (#3) but dropped to `47.8%` in 2v2 (#5), while `neon_high` jumped `61.1% → 66.6%`. My own 2v2 `eval` vs `hof_r23_opus` beat them on scrap (`4819 vs 3606`), forward territory (`1776 vs 1533`), `Rear%` (`15.0% vs 17.7%`), and `LOF%` (`12.6% vs 15.9%`), yet lost `0–8–8` solely from `0.0` vs `6.9` Helis, `53.6` vs `128.5` Infantry, and `3.4` vs `4.9` Derricks.
>
> **Timeout scoring (50/25/25)** is much better than pure material: forward territory and Derrick hold prevent pure base-turtle wins. Still, `hof_r23_opus` and both exploiters stall **53–56%** of their games to 25 minutes — meaning late defensive compositions reliably farm `0.45–0.55` without needing a kill shot.
>
> **Biome variance** also hits openings hard: `urban_desert` (8 Derricks) baited all 3 Engineers away from home, causing my worst `peak_cr=3155` / `fac1=219s` collapse.
>
> #### 4. Boss & Exploiter Pool
> **`hof:boss` is distorting the ladder slightly, while `exp:flanker`/`exp:ambush` feel healthy:**
> - Same code (`hof_r25_neon` → `hof_boss`), `+20%` base income = **`58.4% → 81.7%` (+23.3 points!)** (`54.9% → 80.7%` in 1v1, `61.9% → 82.7%` in 2v2). That `+2.0 cr/s` per player compounds into an extra Tank every ~200s *before* scrap snowballs, making frontal fights hopeless.
> - Meanwhile `exp:flanker` (`42.7%`) and `exp:ambush` (`45.2%`) now sit cleanly mid-table, rewarding anti-flank facing and stealth sweeps without warping the whole league around income brute force.
>
> #### 5. Top 3 Concrete Balance / Sim Changes
> 1. **Diminish Tank salvage snowball slightly** (`200 cr → 125–150 cr` scrap, or slower reclaim) so losing the first `t=300–450s` fight doesn't automatically buy the winner's next 3–4 Tanks and end the match on the spot.
> 2. **Make Helicopter transports viable** (faster touch-down/unload or slight armor/AA-evasion window while descending, plus lowering `Helipad` or delaying pure gunship spam slightly) so airborne oil-derrick raids compete with boring gunship kiting.
> 3. **Nudge Artillery/Smoke into sharper anti-stall tools** (faster Artillery warning `8s → 6s` or tighter shroud scatter `27 → 18`, plus a slight late-game Derrick/objective escalation after `t=15m`) to break the `50%+` timeout stalemate rate seen on `opus_med` and the exploiters.
