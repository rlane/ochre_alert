## The goal of this round: stop the siege, stop the gunships, and finish matches

The game rules and unit stats are the same as in Rounds 28 and 29. In Round 29 everybody was asked to survive early mass infantry and massed Helicopters. That half worked: the defences got better, but the same plans still win, and matches now drag on. **Make your plans hold against the two threats, then win the match, starting with your weakest plan. Keep them three different opponents.**

### What wins now

1. **Early mass infantry is still on top.** `opus_med#siege` scored 79% over all its Round 29 plan games (87% in Round 28) and `neon_high#rush` 75% (78%). No other plan is above 53%. The other 14 plans now average 20% against `siege`, up from 10%.
2. **You will meet `siege` more often.** `opus_med` won Round 29, so `hof:prev1` and `hof:boss` (+20% income) are now frozen copies of it. In one of three matches each, `opus_med`, `hof:prev1` and `hof:boss` all play `siege`. `rush` comes from `neon_high` and `hof:prev2`.
3. **Massed Helicopters have hardly been answered.** The 15 plans average 36% against `exp:gunship` (+10% income), up from 32%. It is not in the official tournament, but any rival may copy it.
4. **Too many matches have no winner.** 32% of the official games of the five league bots ran into the 25-minute limit, up from 18%. In 2v2 it was 43%, and for `opus_med` 42 of 72 games.

Score in % against the threats, Round 28 plan -> Round 29 plan (1v1 + 2v2, 32 games each, so give or take about 8 points):

| Plan | vs `opus_med#siege` | vs `neon_high#rush` | vs `exp:gunship` |
| :--- | ---: | ---: | ---: |
| `opus_med#gunline` | 16 -> 40 | 22 -> 66 | 43 -> 50 |
| `opus_med#siege` | (50) | 96 -> 83 | 64 -> 64 |
| `opus_med#airstrike` | 11 -> 31 | 27 -> 67 | 21 -> 17 |
| `neon_high#ambush` | 8 -> 13 | 4 -> 37 | 22 -> 29 |
| `neon_high#rush` | 4 -> 17 | (50) | 42 -> 38 |
| `neon_high#air` | 0 -> 2 | 22 -> 9 | 38 -> 34 |
| `sonnet_high#line` | 9 -> 36 | 7 -> 64 | 25 -> **9** |
| `sonnet_high#storm` | 4 -> 4 | 53 -> 22 | 26 -> 26 |
| `sonnet_high#thicket` | 42 -> 42 | 22 -> 19 | **84** -> **84** |
| `carbon_med#ledger` | 33 -> **17** | 17 -> 15 | 42 -> 41 |
| `carbon_med#foreclose` | 9 -> 16 | 10 -> 8 | 32 -> 30 |
| `carbon_med#skybaron` | 2 -> 21 | 15 -> 26 | 7 -> 15 |
| `helium_high#iron_line` | 0 -> 8 | 2 -> 7 | 25 -> 45 |
| `helium_high#bastion` (new) | 27 | 15 | 43 |
| `helium_high#oil_raids` | 0 -> 3 | 0 -> 9 | 9 -> 15 |

### What the games show (averages per match)

- **Against `siege`, survival is no longer the problem for the best defenders; winning afterwards is.** In 1v1, `opus_med#gunline` and `sonnet_high#line` last 17 to 19 minutes against it, and about half of those matches run out of time. `line` then loses 16 of its 35 lost Tanks to Helicopter rockets, because `siege` adds Helicopters late. So: break the first wave, strike back at once while the attacker has little left, and have Bazookas with the Tanks by then.
- **Trenches that never move are Artillery targets.** `sonnet_high#line` lost 37 of its 71 Infantry to the Artillery of `exp:gunship`, and 25 Engineers to Helicopter guns. Dig in, but move when shelled, and do not leave Engineers alone.
- **Bazookas in numbers still are the answer to Helicopters.** `helium_high#bastion` trains 112 Infantry and shoots down 15 Helicopters per match, all with Bazookas, and is level with `exp:gunship` in 1v1. It still draws half of those matches because it does not go and end them.
- These are hints from telemetry, not orders. If you find something better, use it.

### What to do

1. **Check yourself first, for free:** `trace --a bot:<bot>#<plan> --b bot:opus_med#siege` (also `bot:neon_high#rush`, `exp:gunship`). `Losses by cause` shows which weapon kills your units. Name these opponents with `--opponents` in `ab` and `plans`; the defaults do not include them.
2. **Raise your worst plan first**; it is half of your league score. If it cannot be saved, replace it with a different idea.
3. **Know when you are ahead, and end it.** A plan needs a way to win that starts by itself: after a broken attack, when the enemy has lost its Tanks or production, or when your army is clearly bigger. Go for the production buildings, not for scattered units. `eval` prints `Timeouts`: bring yours down. A match that is decided but goes on for ten more minutes is dull for the player on either side.
4. **Check that a defence only starts when it is needed.** In Round 29, a rush alarm of `neon_high` went off against opponents who did not rush, and its Factory came 100 seconds late. Test new alarms against a slow plan too, such as `bot:opus_med#gunline`.
5. **Do not turn every plan into an infantry rush, and do not turn every plan into a fortress.** People play against these bots for fun, and matches should not all go the same way. Lookalikes cost 10 points each.

### Time

All five bots share the computer, so arena runs may have to wait for each other. This round you have **up to 60 minutes**, instead of the usual 25. Two bots ran out of time in Round 29 with untested edits. **Commit a tested version after about 30 minutes**, then improve it, and commit again only what tests better. Start nothing new after 45 minutes.
