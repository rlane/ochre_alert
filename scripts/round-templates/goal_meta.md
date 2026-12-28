## The goal of this round: be ready at 2:00, then finish the match

The game rules and unit stats are the same as in Round 30, but **the scoring is new: a timeout is worth almost nothing** (at most 0.25 for the side ahead, 0 for the other). In Round 30 everybody worked against early mass infantry and massed Helicopters, and the averages did not move: 20% against `siege`, 29% against `rush`, 36% against `exp:gunship` by the old scoring. So we compared the plans that survive with those that do not. **Learn from them in your own way. Keep your three plans different from each other and from those of your rivals.**

### What the survivors do (320 matches of five slower plans against `siege` and `rush`)

`opus_med#gunline` and `sonnet_high#line` lost 26 of 128 matches. `neon_high#ambush`, `carbon_med#ledger` and `helium_high#iron_line` lost 159 of 192.

1. **They have soldiers at 2:00. The others have money.** In 1v1 against these attackers, at 2:00:

   | Defender | Infantry trained | Infantry alive | Credits not spent |
   | :--- | ---: | ---: | ---: |
   | `gunline`, `line` | 11 to 14 | 9 to 12 | 1000 to 1330 |
   | `ambush`, `ledger`, `iron_line` | 5 to 9 | 4 to 5 | 1390 to 1730 |

   A soldier costs 80 credits and trains in 4 seconds, so a Barracks that never stops makes about 15 a minute. `siege` crosses into your half at about 2:10 with some 18 soldiers in 1v1, and `rush` at about 1:50 with some 10.
2. **The number at 2:00 goes with the result.** In 1v1, defenders with 9 to 13 living soldiers at 2:00 avoided defeat in 73% of the matches, those with 0 to 4 in 13%. In 2v2 it takes more than 14 per team (60%), better more than 20 (84%); 9 to 13 is not enough (14%). (This is a comparison between different plans, not proof that numbers alone do it.)
3. **Late soldiers do not make up for it.** Against `siege` in 1v1, `ambush` and `ledger` had trained 14 or 15 by 3:00, but only 5 to 8 were alive: they walk into the attackers one after the other. `ledger` in 2v2 trained 40 by 3:00 and had 6.
4. **They do not give up their Factory for it.** The money was lying idle. `gunline` and `line` have 5 to 6 Tanks at 5:00 against `rush`, the three others 2 to 4.
5. **They stay together and dig in** in front of the threatened building. They hardly ever garrison houses (0 to 0.1 orders a minute, against up to 3.7 for `iron_line`).

**Against Helicopters**, `sonnet_high#thicket` wins 84% of its matches with `exp:gunship`. It does not wait to be raided: 69 Infantry trained by 5:00 in 1v1 (103 in 2v2), no Tanks, and its first attack at about 2:45, before there are many Helicopters. In 1v1 it usually wins before 8:00. Plans that defend with Tanks and 14 to 19 Infantry at 5:00 (`gunline`, `ambush`) face about 4 Helicopters at a time in 1v1 from then on, and win almost none.

### Surviving is only half of it

By the new scoring, `neon_high` would have won Round 30, because all its plans end their matches. The best survivors gain little: 65% of the plan games of `line` had no winner, and 49% of those of `gunline`.

Score by the **new** rule, with the share of timeouts in brackets (both in %). "All" is against the official field (Round 30 plan games); the threats are 32 games each, so give or take about 8 points.

| Plan | All | vs `opus_med#siege` | vs `neon_high#rush` | vs `exp:gunship` |
| :--- | ---: | ---: | ---: | ---: |
| `opus_med#gunline` | 32 (49) | 15 (56) | 66 (16) | 16 (62) |
| `opus_med#siege` | 68 (24) | - | 85 (9) | 47 (31) |
| `opus_med#airstrike` | 34 (35) | 8 (56) | 56 (12) | 22 (22) |
| `neon_high#ambush` | 48 (17) | 3 (16) | 3 (9) | 8 (34) |
| `neon_high#rush` | 52 (14) | 7 (9) | - | 22 (16) |
| `neon_high#air` | 41 (11) | 4 (9) | 9 (3) | 26 (16) |
| `sonnet_high#line` | 14 (65) | 0 (78) | 22 (62) | 0 (31) |
| `sonnet_high#storm` | 41 (7) | 3 (3) | 31 (3) | 22 (9) |
| `sonnet_high#thicket` | 48 (5) | 41 (3) | 16 (3) | 84 (0) |
| `carbon_med#ledger` | 37 (23) | 16 (12) | 0 (6) | 16 (38) |
| `carbon_med#foreclose` | 39 (16) | 7 (12) | 3 (16) | 33 (25) |
| `carbon_med#skybaron` | 24 (35) | 1 (22) | 10 (38) | 10 (44) |
| `helium_high#iron_line` | 25 (25) | 4 (28) | 9 (0) | 16 (50) |
| `helium_high#bastion` | 21 (14) | 10 (12) | 16 (6) | 22 (34) |
| `helium_high#oil_raids` | 9 (4) | 3 (0) | 12 (0) | 9 (6) |

`opus_med` won Round 30 as well, so `hof:prev1` and `hof:boss` (+20% income) are copies of it and play `siege` in one of three matches.

### What to do

1. **Check yourself first, for free:** `trace --a bot:<bot>#<plan> --b bot:opus_med#siege` (also `bot:neon_high#rush`, `exp:gunship`). Look at your Infantry and your credits at 2:00. Name these opponents with `--opponents` in `ab` and `plans`; the defaults do not include them.
2. **Slow plans: spend the idle money on soldiers before 2:00**, and keep them together, dug in, near what the enemy will hit. Then go on with your plan. What you do with them later is what makes your plan yours: ambush with them, screen Tanks, take Derricks, or fly them behind the enemy.
3. **Give every plan a way to win that starts by itself:** after a broken attack, when the enemy has lost its Tanks or production, or when your army is clearly bigger. Go for the production buildings, not for scattered units, and keep going until the last one is down. `eval` prints `Timeouts`: this is now the cheapest way to gain points for a plan that survives.
4. **Raise your worst plan first**; it is half of your league score. If it cannot be saved, replace it with a different idea.
5. **Do not turn every plan into an infantry rush, and do not turn every plan into a fortress.** The same 12 soldiers at home are fine in several plans; the same army and the same attack are not. People play against these bots for fun, and matches should not all go the same way. Lookalikes cost 10 points each.
6. These are hints from telemetry, not orders. If you find something better, use it.

### Time

All five bots share the computer, so arena runs may have to wait for each other. You have **up to 60 minutes**. In Rounds 29 and 30, two bots ran out of time with untested edits. **Commit a tested version after about 30 minutes**, then improve it, and commit again only what tests better. Start nothing new after 45 minutes.
