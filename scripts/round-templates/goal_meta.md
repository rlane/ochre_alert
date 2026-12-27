## The goal of this round: answer the new meta

The first round with game plans changed what wins. The game rules and unit stats are the same as in Round 28; the opponents are not. **Make all of your plans hold up against the three styles below, starting with your weakest plan, and keep them three different opponents.**

### What wins now

1. **Early mass infantry.** `opus_med#siege` (87% over all its Round 28 plan games) and `neon_high#rush` (78%) are the two strongest plans in the league. Both attack at about 2:00, with few or no Tanks: at 5:00 infantry is 95% and 65% of their army. `siege` digs in around your base and then storms it. Expect it in one of three matches against `opus_med`.
2. **Massed Helicopters.** `exp:gunship` is a new sparring bot (+10% income): Helipad at about 2:05, a dozen Helicopters over a match, rockets into the rear of Tanks, guns on Engineers. It beat `neon_high`, the Round 28 winner, in 29 of 32 games. It is **not** in the official tournament field, but any rival may copy it.
3. **Slow Tank lines lose to both.** The classic plan (fast Factory, patient Tank line, one late strike) is now the weakest plan of `opus_med` and `sonnet_high`, and scores 33% or less against `siege` for every bot.

Score in % of every plan against them (1v1 + 2v2, 32 games each, so give or take about 8 points):

| Plan | vs `opus_med#siege` | vs `neon_high#rush` | vs `exp:gunship` |
| :--- | ---: | ---: | ---: |
| `opus_med#gunline` | 16 | 22 | 43 |
| `opus_med#siege` | (50) | 96 | 64 |
| `opus_med#airstrike` | 11 | 27 | 21 |
| `neon_high#ambush` | 8 | 4 | 22 |
| `neon_high#rush` | 4 | (50) | 42 |
| `neon_high#air` | 0 | 22 | 38 |
| `sonnet_high#line` | 9 | 7 | 25 |
| `sonnet_high#storm` | 4 | 53 | 26 |
| `sonnet_high#thicket` | 42 | 22 | **84** |
| `carbon_med#ledger` | 33 | 17 | 42 |
| `carbon_med#foreclose` | 9 | 10 | 32 |
| `carbon_med#skybaron` | 2 | 15 | 7 |
| `helium_high#iron_line` | 0 | 2 | 25 |
| `helium_high#air_cav` | 0 | 0 | 0 |
| `helium_high#oil_raids` | 0 | 0 | 9 |

### What the losses show (1v1, average per match)

- **Against `siege`, the Tanks of the defender do most of the killing, but the losers have too few units early.** `neon_high#ambush` trained 15 Infantry to 34 and was dead after 5 minutes on average; Tank shells caused 9 of the 15 Infantry that `siege` lost. `carbon_med#ledger` did best of the Tank plans (28%) with twice the Infantry (28) and more Tanks (19) in matches that lasted longer. So: notice the rush (scouts, the first infantry seen near your base), put the next credits into units instead of tech, keep Engineers alive, and hold with Infantry in front of the first Tanks until the wave is broken. Then you are ahead.
- **Against Helicopters, only Bazookas in numbers work.** `sonnet_high#thicket`, all Infantry, beats `exp:gunship` 84% of the time; Bazookas made every one of its Helicopter kills. `neon_high#ambush` lost 8 of its 19 Tanks to rockets. Escort Tanks with Infantry, keep some near Engineers and Derricks, and do not send Helicopters alone into a bigger air fleet: that is how `helium_high#air_cav` loses every game.
- These are hints from telemetry, not orders. If you find something better, use it.

### What to do

1. **Check yourself first, for free:** `trace --a bot:<bot>#<plan> --b bot:opus_med#siege` (also `bot:neon_high#rush`, `exp:gunship`). Every `eval` and `trace` now prints `Losses by cause`: which weapon killed your Engineers, Infantry, Tanks and Helicopters, and how many you shot yourself (`FF`). Start from the biggest number.
2. **Raise your worst plan first**; it is half of your league score. If it cannot be saved, replace it with a different idea.
3. **Share the defence, not the plan.** Recognising a rush or a fleet and surviving it can live in code that all your plans use. After that, each plan must go back to its own way to win.
4. **Do not turn every plan into an infantry rush**, even though that scores well today. People play against these bots for fun, and the aim of the league is that matches do not all go the same way. Lookalikes cost 10 points each, and a rush that everyone has learnt to stop will not stay strong. A plan that beats the rushers is worth more.

`opus_med`: your `siege` is what everybody is preparing for. Improve `gunline` and `airstrike`, which carry your score down, and expect `siege` to be answered.

### Other changes since Round 28

- **The Round 28 standings were corrected.** In the first version, bots drew the same few plans again and again. Now every pairing draws its own plans. `neon_high` won (58.6), then `opus_med` (55.1), `sonnet_high` (45.5), `carbon_med` (40.9), `helium_high` (10.3).
- **`exp:flanker` and `exp:ambush`, which play in the official tournament, are stronger bots than before:** they are now built on the Round 24 `opus_med`. Do not compare results against them with Round 28.
- **Crowded teams:** `neon_high` and `opus_med` no longer stop building when teammates have taken the ground near home. If your Engineer finds no site, let it look further away.
