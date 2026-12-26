## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; runs `support` before `macro_plan`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) with Round 19 tuned defaults (`retreat_ratio=1.30`)
- `genome.json` — shipped evolved genome file (defaults override changed genes; never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `best_tank_ground`, Forest/Crops/urban-garrison stealth cover, wing-first 3-sector unexplored sweep, exact footprint build-site search
- `state.rs` — `Memory`, `StrategyMode` (`Opening`/`CreepAmbush`/`PincerAssault`/`BaseDefense`/`Regroup`), enemy velocity/heading & stationary tracker, battle kill/loss ledger, break-off & 2v2 synced launch logic, scout-safe `detect_base_threat`
- `macro_plan.rs` — `2I+2E+1I` (1v1) / `2I+1E+1I` (2v2) opening Barracks queue (scout-guarded Factory timing), idle-Factory-only upkeep reserve, Artillery/Smoke save latches, scrap-responsive 2v2 Engineer scaling
- `engineers.rs` — 54t-aware threat evasion & safe-point clearance (with unseen Tank-shell noise guard), multi-Derrick capture, 1720-cr Factory pre-staging, safe area-collect scrap (`scrap_id: 0`, 155t range), safe frontline field repair
- `infantry.rs` — wing-first 3-sector unexplored opening sweep, fearless `HoldFire` stealth spotter network (Forest/urban garrisons/Crops), flank/Derrick watchers, forward (+13t) fortified Bazooka & anti-scout screen
- `tanks.rs` — live-combat Factory docking repair (removed `!is_busy` bug), force-move `Regroup`/`BaseDefense`, sticky 2–3 Tank `split_home_reserve` during pushes, river-safe dry-bank staging & wider `±16t` 2v2 team concave
- `tank_combat.rs` — wide-concave `FormationMove` with `force_move` disengage, strict Tank-first stationary `issue_focus_fire`, water-aware Anvil+Hammer `PincerAssault`, surgical Derrick raid squad & backoff
- `support.rs` — stationary-cluster `ArtilleryCall`, defensive `SmokeCall` (retreating/outnumbered Tanks or sieged Factory), 2v2 `MapPing` (`Attack`/`Defend`)
- `thoughts.rs` — live hype-man sports commentator persona (read-only state reflection; reports break-off loss/kill ledger)

## Round 19 Upgrades (1v1 +19.2%, 2v2 +26.8%, Boss 61.5%, Ambush 53.1%)
Solved the all-or-nothing collapse, broken retreat execution, zero home reserve, Factory docking bug, Engineer mortality, and late opening Factory:

1. **Real Tactical Break-Off & Retreat Execution (`state.rs`, `tank_combat.rs`, `tanks.rs`, `genes.rs`):** Fixed three compounding bugs that kept Tanks fighting to the death: lowered `retreat_ratio` (`1.55 -> 1.30`) and `close_brawl`/`winning_globally` multipliers, added losing-trades break-off (`my_tanks_lost_recent >= enemy_tanks_killed_recent + 2.5`), exited stalled/bleeding `PincerAssault` directly into `Regroup` (240–260t duration with chase extension and `hold_frac` reset), added `force_move` on `issue_tank_formation` (`CriticalSurvival`, ignores `is_shooting()`), and gated `Regroup` focus-fire to settled rally Tanks so `AttackEntity` never cancels retreats.
2. **Home Reserve & Synchronized 2v2 Launches (`tanks.rs`, `state.rs`, `tank_combat.rs`):** Added `split_home_reserve` (holds 2–3 closest-to-home Tanks during `PincerAssault` or calm >=12-Tank forces without touching the t=300–450s midfield battle). Fixed 2v2 `battle_won_push` (now checks kill lead + `ratio >= 1.05` + `team_tanks >= 16`), synced `ally_called` (`team_tanks >= 15`), widened 2v2 staging to `±16t`, and kept standing/pincer wings on the same dry bank on river maps (`alpine_village`).
3. **Factory Docking Fix (`tanks.rs`):** Removed the `!t.is_busy` gate on `RepairAtBuilding` (which blocked shooting wounded Tanks from docking); raised `max_dock` to `all_tanks / 3`, boosting docking 2–3x and slashing `Units Lost`.
4. **Engineer Survival & Opening Factory Guard (`engineers.rs`, `state.rs`, `macro_plan.rs`):** Raised Engineer threat/safe clearance from `26-34t` to `40-56t` (outside 54t Tank cannons) plus unseen Tank-shell noise avoidance, gated `RepairUnit` on target safety, pulled frontline Engineers to `42t` during active duels, lowered 2v2 3rd-Engineer scrap trigger (`400 cr`), and stopped lone distant opening scouts from triggering `base_threat` and delaying Factory to 200s+.
5. **Active Support Ordering (`mod.rs`, `support.rs`, `macro_plan.rs`):** Moved `micro_support` ahead of `plan_production` with Artillery/Smoke save latches (`Arty=10, Smk=4` vs Boss, up from `0`).
6. **Rejected Experiment:** Lowering `prior_tanks` (`34 -> 28`) and adding an aggressive `supply_crush` (`21T`/`32T`) launch hurt both modes (`1v1 82.2% -> 80.3%`, `2v2 66.7% -> 58.1%`) by walking into `exp:ambush` traps; fully reverted.

## Round 19 Verification (`--max-mins 25`, 0 warnings, 0 APM drops)
- **1v1 `check` vs `hof:prev1` / `opus_med` (32g):** `63.0%` (`19W-11L-2TO`) -> **`82.2%`** (`22W-4L-6TO`, Edge 6/0, `+266.2` Elo; `alpine_village 34.7% -> 71.4%`, `urban_desert 90.0%`, `farmland 87.4%`; Spotter fire `21,046` vs `8,871`, Units Lost `52.1` vs `122.9`).
- **2v2 `check2v2` vs `hof:prev1` / `opus_med` (32g):** `39.9%` (`9W-17L-6TO`) -> **`66.7%`** (`13W-7L-12TO`, Edge 12/0, `+120.4` Elo; `alpine_village 23.3% -> 53.1%`, `urban_desert 37.8% -> 64.5%`, `farmland 62.0% -> 85.1%`; Spotter fire `34,249` vs `16,055`, Units Lost `91.8` vs `209.4`).
- **1v1 vs `hof:boss` (+20% income, `mini=64g`):** **`61.5%`** (`30W-20L-14TO`, Edge 12/1, `+81.5` Elo; `alpine_village 54.1%`, `urban_desert 66.1%`, `farmland 64.6%`; Scrap `2759` vs `2162`, Derricks `11198` vs `10044 cr`, Tanks `43.4` vs `41.5`).
- **1v1 vs `exp:ambush` (+10% income, `mini=64g`):** **`53.1%`** (`28W-27L-9TO`, Edge 7/1, `+21.3` Elo; `urban_desert 66.7%`, `farmland 54.9%`, `alpine_village 37.8%`).

## Next Hypotheses (Round 20)
1. **Counter `exp:ambush` on `alpine_village` (`37.8%`):** Send an Infantry sweeper pair to flush garrisoned urban/bridgehead spotters (`Gar=1318` vs our `258`) and shell garrisoned buildings when our spotters reveal them.
2. **Close `Tank Flank%` (`55–62%`):** Keep retreating/docking Tanks reversing or staggered under defensive Smoke so fewer rear (`1.65x`) shells land during `Regroup` and docking pullouts.
3. **2v2 Scrap & Artillery Parity (`2269` vs `2594 cr`, `Arty=0` in 2v2):** Add `MapPing::Scrap` coordination in 2v2 after won battles and lower 2v2 `arty_min_value` slightly for dense enemy team lines.
