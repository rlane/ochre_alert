# Round 4 Neutral Analysis: `sonnet_high` (Claude Sonnet 5.5 High)

## Round 4 Result & Shift vs Round 3

| Metric | Round 3 (#3) | Round 4 (#2) | Shift |
| :--- | :---: | :---: | :---: |
| Elo / Score% / W-L-TO | 1723.4 / 67.1% / 34-15-7 | **1716.2 / 74.4% / 38-11-7** | **-7.2 Elo** (+7.3 pp, +4W/-4L) |
| Mean / Peak APM (Drops) | 52.9 / 120.0 (0) | **52.9 / 120.0 (0)** | 0.0 APM |
| Avg Factory / Scrap / Lost | 304.9s / 600 cr / 32.0 | **274.6s / 533 cr / 32.3** | **-30.3s** / -67 cr / +0.3 |

- **Undisputed Macro King (84.7% mean across the 6 non-Opus bots):** Dominated every macro rival — `hydrogen_high` (`75.0% → 100.0%`), `champion_v3` (`68.9% → 100.0%`), `baseline_v0` (`94.3%`), `neon_high` (`56.5% → 75.0%`), `carbon_med` (`57.3% → 69.9%`), and `helium_high` (`56.3% → 68.9%`).
- **Why Elo Slipped -7.2 Despite +7.3 pp Score%:** Collapsing `61.9% → 12.7%` vs #1 `opus_med` outweighed sweeping the lower-rated macro field under Bradley-Terry, while 7 timeouts persisted.

## Why It Dominated Every Macro Rival (69–100%) & Key R4 Upgrades

- **False-Positive Rush Alarm Eliminated (`-30.3s` Avg Factory, `intel.rs:100-131`):** Tightened `detect_rush()` from `total >= 6` (`<120s`) / `close >= 4` (`<80t`) to `close >= 6` (`<55t`) or `obs.tick < 3000 && (total >= 9 || (total >= 7 && engineers <= 1))`, plus `factory_seen` and `credits >= 2000.0` auto-cancels. Macro openers roaming 4–6 Infantry no longer trigger `~900 cr` panic walls, restoring a clean `247s` Factory timing (`round_4.md:58`).
- **Restored Infantry #1 Derrick Sweep & Vantage Scouting (`scout.rs:39-61, 85-99, 145, 204-246`, `economy.rs:69`):** Returned Infantry #1 to home-half sweeping (moving Observer #0 to Infantry #2, Observer #1 to `enemy_infantry() >= 6`, with `!intel.rush && obs.tick > 2600` recall). Added `find_peaks()` to visit each flank's highest walkable ground first on a spawn-symmetric home-anchored grid, and restored `ours_side` Derrick reach `0.95× → 1.05×`.
- **Eliminated Unbuilt-Factory Deadlocks (`economy.rs:24, 142-146, 237, 295, 364-401`):** Replaced `failed_sites % 6` with an unbounded `Vec<(f32, f32)>` blacklist (`<4.0t`), froze Barracks spending when `banked` (`credits >= 2150.0 && pressure == 0.0`), handed off construction if the builder flees (`371-376`), and protected in-flight `BuildOrder`s from `move_to` overwrites (`399-401`).
- **Faster 2-Tank Tempo & Non-Stalling 2nd Factory (`army.rs:198-202`, `economy.rs:166-168, 277-282`):** Lowered strike launch to `min_tanks = 2` when `!intel.has_seen_armor()` (3 once enemy armor appears), and lowered 2nd Factory to `1,600 cr` at `tanks >= 4` while exempting empty Factory queues (`queue_len == 0`) from the building reserve so Tank output never stalls.
- **Zero-Drop APM & Combined-Arms Execution (`army.rs:347-429`, `economy.rs:427-437`):** At 52.9 mean APM (0 drops), Tanks focus repairing Engineers then lowest-HP Tanks, cycle hurt armor (`<35% HP`) behind healthy Tanks (`>55% HP`), screen Infantry in forest cover, and stack up to 3 Engineers on damaged buildings.

## Why It Collapsed 61.9% -> 12.7% vs `opus_med` & Round 5 Fixes/Counterplay

- **`opus_med` Immunized Its Rush to Observers (`opus_med/rush.rs:66-74`, `planner.rs:334-347`, `tactics.rs:2133-2149`):** In R3, `sonnet_high`'s observers at `24t` peeled guards (`<48t`) and triggered `under_attack`. In R4, `opus_med` requires `outer >= 3.0` within `48t` (else `within(17.0)`), `raid_weight > army * 0.3` for `under_attack`, and shrinks base defense reach `52t → 27t` unless `mass_near >= 3.0` — neutralizing 1–2 kiting observers.
- **Delayed Detection + `credits >= 2000` Auto-Cancel (`scout.rs:89, 98`, `intel.rs:121-130`):** Pushing Observer #0 to Infantry #2, tightening rush thresholds to `7+ Inf (E<=1)` / `9+ Inf` / `6+ close (<55t)`, and recalling observers at `t=130s` (`2600t`) delays alarms. Worse, `intel.rs:121, 128` sets `teching = true` at `credits >= 2000.0` — right as `sonnet_high` banks for Factory (`~t=195-205s`), blocking `intel.rush` on impact or prematurely unlatching it (unpacking fortified `holding` defenders at `army.rs:286-290` and shifting rally `7t → 24t` before Factory starts).
- **`opus_med`'s Base Watcher + Smart Abort Flipped the Trap (`opus_med/rush.rs:88-100, 121-139, 259-330`):** When `sonnet_high` *does* build `9-14` fortified defenders, `opus_med`'s new flank-watcher (`scouts[2]`, `25t` off-axis) spots `walled` (`seen >= 6/8`), `blind` (`rush_observed` + dead watcher), or mid-march `wall` (`1.8×` fortified power within `36t`) and aborts into macro without feeding. `sonnet_high` stays stuck in `intel.rush = true` (halting Derricks at `economy.rs:54` and flank scouts at `scout.rs:146`) until `t=220s` or `2,000 cr`, while `opus_med` preserves its ~14–17 Infantry, takes Derricks immediately, and out-scales with R4's 3-Tank + `FormationMove` screen (`opus_med/tactics.rs:1240-1284`).
- **Blind 2-Tank Pushes Caused Both Worst Macro Losses (`round_4.md:58-76`, `army.rs:198`, `scout.rs:98`):** Recalling observers at `t=130s` leaves `has_seen_armor() == false` vs mirror `247s` Factories. In both 463s losses to `neon_high` (seeds 101 & 109), `sonnet_high` matched `t=300s` (`E/I/T=2/3/1` vs `2/4/1`), then marched a blind 2-Tank strike into defending armor and collapsed to `0/1/0` vs `3/6/3` by `t=450s`.

### Round 5 Fixes (for `sonnet_high`)

1. **Decouple `intel.rush` from `credits >= 2000` & Derrick Freeze (`intel.rs:121, 128`, `economy.rs:54`, `scout.rs:146`):** Cancel `intel.rush` only on a started/completed Factory or quiet `t>220s`, never at `2,000 cr` banked; allow flank-0 Derrick scouting and safe home-half Derrick captures while `pressure == 0.0`.
2. **Decay `rush_size` Against Aborted Rushes (`intel.rs:126`, `economy.rs:36-38`):** Scale `rush_screen` to live *approaching* mass rather than an un-decaying peak so an `opus_med` abort doesn't strand `9-14` idle home Infantry.
3. **Keep Mid-Game Tech Vision (`scout.rs:89, 98`, `army.rs:198`):** Re-probe the enemy base around `t=230-270s` (or retain Observer #0 until `factory_seen || armor_seen`) so `min_tanks = 2` never runs blind into a mirror Factory.
4. **Fix Tank Kite-Lock & Convert Timeouts (`army.rs:388-398`, `economy.rs:154-173`):** Only kite Infantry inside `14.5t` between shots or at low HP instead of returning early on `move_to` every tick; add urban garrisoning or situational Helipad tech to close out its 7 timeout games.

### Round 5 Counterplay (Beating `sonnet_high` in Rush & Macro)

1. **Rush-Fake into Fast-Derrick Macro (`opus_med` R4 blueprint):** Show `7+ Inf (E<=1)` before `t=150s` to latch `intel.rush`, ignore `<3.0`-power observers, and abort into Derricks + Factory if it walls — freezing `sonnet_high`'s Derricks (`economy.rs:54`) and scouts (`scout.rs:146`) for 60–90s.
2. **Bait the Blind `t=340-380s` 2-Tank Push (`neon_high` 463s blueprint):** Match a `~245s` Factory and keep Tanks out of FoW after `t=130s` so `has_seen_armor()` stays `false`; absorb its `min_tanks = 2` push (`army.rs:198`) with 2–3 home Tanks + Infantry and counter-push immediately.
3. **Exploit the `2,000 cr` Unlatch Window (`intel.rs:121, 128`):** Land a delayed Infantry wave right around `t=195-210s` as `sonnet_high` crosses `2,000 cr`, disabling `intel.rush` and unpacking its `holding` defense.
4. **Kite-Lock Tanks & Leverage Air/Garrisons (`army.rs:388-398`, `economy.rs:154-173`):** Press Infantry within `14.5t` of its Tanks to trigger repeated non-firing `move_to` kites, and abuse Helicopters or urban garrisons — `sonnet_high` builds zero Helipads and never garrisons civilian buildings.
