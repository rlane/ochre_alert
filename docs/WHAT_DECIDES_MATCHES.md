# What Decides Matches

Written 2026-12-28 from the Round 31 bots (`varied-macro` at `316c641`).

**In short: the two plans decide most of it before the first shot. After that, extra income and extra soldiers in the first few minutes help most, and the outcome is mostly visible by 7 minutes.**

| Question | Answer |
|---|---|
| How often do the two plans alone name the winner? | 74% of decided 1v1 games, 75% in 2v2 (a coin gets 50%) |
| When does a game turn for good? | Half have turned by about 6 minutes; the middle decided game lasts 11:42 |
| What helps most, for one side? | One Derrick's worth of extra income from 2:00: +18 points of win rate |
| How often does a nearly lost side come back? | 14% of decided 1v1 games, 12% in 2v2 |
| How much is luck? | A single extra credit at 1:00 changes the result of 19% of games |

## How this was measured

- **Games.** 3,000 1v1 and 1,200 2v2 games between two plans of different bots, drawn evenly from all 15 plans, over all maps and sizes. 474 of the 1v1 games (16%) and 293 of the 2v2 games (24%) timed out.
- **The critic.** I took "your critic" to mean the small neural network from the neural league that sees both sides and estimates who is winning, not the design critic in `CRITIC_PERSONA.md`. The league's own critic was trained on older bots, so I trained a new one on these games. It is always judged on games it was not trained on. When it says 75%, that side wins 75% of the time.
- **Gifts.** The critic shows what goes along with winning, not what causes it. So I replayed the same 1v1 games and gave one side a small present. The change in win rate is caused by the present. Each test uses 600 games, minus those already over. Changes are measured against replays with a gift of 1 credit, and a timeout counts as half a win.

## 1. The plans decide most of it

Knowing only the two plans picks the winner of 74% of decided games. Watching the game does not beat that until about 5 minutes in.

| Time | Right from the plans alone | Right from watching (critic) | Both together |
|---|---|---|---|
| 1:00 | 74% | 51% | 74% |
| 2:00 | 74% | 64% | 74% |
| 3:00 | 74% | 67% | 76% |
| 4:00 | 74% | 73% | 79% |
| 5:00 | 74% | 76% | 81% |
| 7:00 | 75% | 86% | 88% |
| 10:00 | 78% | 92% | 92% |

(1v1, games still running at that time.)

**Mostly this is some plans being better, not plans countering each other.** One strength number per plan already gets 72%; adding who-beats-whom gets 74%. In 42% of plan pairings, one side wins at least 80% of decided games. Only three weaker plans won more than 60% against a clearly stronger one, and with 18 to 28 games each, only the first is certain:

- `neon_high` `air` beats `sonnet_high` `line` (89%)
- `helium_high` `bastion` beats `opus_med` `airstrike` (67%)
- `sonnet_high` `storm` beats `neon_high` `ambush` (61%)

Strongest to weakest in 1v1: `siege`, `gunline`, `rush`, `ambush`, `airstrike`, `skybaron`, `ledger`, `line`, `thicket`, `spearhead`, `foreclose`, `storm`, `air`, `iron_line`, `bastion`. A plan's strength includes how well its bot plays it.

## 2. What causes wins: income and early soldiers

Change in win rate, in points, for the side that got the gift. The margin is about ±3 points (two standard errors), so anything under 3 may be nothing.

| Gift | 1:00 | 2:00 | 3:00 | 5:00 | 7:00 | 10:00 |
|---|---|---|---|---|---|---|
| +4 credits a second for the rest of the game (what one Derrick pays) | | **+18.0** | | **+7.8** | | |
| 5 Infantry (400 credits) | **+10.8** | **+9.0** | **+4.5** | **+4.2** | +2.1 | +1.8 |
| 400 credits | **+7.8** | **+7.5** | **+4.3** | **+4.0** | -0.4 | +1.2 |
| 1 Tank (400 credits) | | | | **+4.6** | +1.7 | +2.8 |
| 4 Engineers (400 credits) | **+4.0** | | +1.9 | | | |
| An enemy Derrick changes hands | | | **+3.8** | **+4.3** | | |
| The nearest neutral Derrick | -0.2 | +1.7 | +0.4 | +0.2 | -0.8 | |

- **Early beats late.** The same 400 credits are worth about twice as much in the first two minutes as at 3:00 to 5:00, and nothing measurable from 7:00.
- **Steady income beats everything.** One Derrick's worth from 2:00 adds up to about 2,300 credits by the end of a typical game, and wins 18 points.
- **Soldiers are at least as good as the credits that buy them.** The bots do not lose anything by having the credits turned into Infantry at once. The 3-point gap at 1:00 is within the margin.
- **Engineers are the weakest way to spend 400 credits early.** The bots already make enough of them.
- **It is holding Derricks that pays, not taking one.** Handing over an enemy Derrick is worth only about 4 points, half or less of the same income made permanent, most likely because Derricks change hands again. Being given a neutral Derrick is worth nothing measurable. That test is weak, though: at 1:00 the side would soon have taken it anyway, and by 5:00 there was usually none left to give.

## 3. What a winning position looks like

How often the side that leads goes on to win (decided 1v1 games):

| Time | Leads in army value | Leads in Derricks |
|---|---|---|
| 3:00 | 50% | 70% |
| 5:00 | 68% | 74% |
| 7:00 | 78% | 81% |
| 10:00 | 85% | 87% |

- **At 3:00 the bigger army says nothing; the Derrick lead does.** When the two disagree at 3:00, the side with the Derricks wins 73% of the time. By 7:00 this has reversed and the army wins 64%.
- **The number of Infantry says almost nothing** at any time up to 10:00. This does not contradict the gifts: a plan with more Infantry has usually given something else up for it, while a gift is free.
- **In the minute that swings a game most**, before 3:00 the winner gains Derricks (+1.8 against +0.3) and Infantry (+4 against +1). After 5:00 it is a battle: the loser loses twice as many units as the winner (about 13 against 6).

## 4. Why some games never finish

- **It is mostly the plan.** `line` times out in 35% of its games, `airstrike` in 26%, and `skybaron` and `bastion` in 24%. `thicket` (1%), `spearhead` (3%) and `storm` (4%) nearly always finish.
- **Bigger maps time out more:** 9% on size 192, 17% on 256, 21% on 320.
- **Fewer fights.** At 10:00, sides in games that will time out have lost 34 units each instead of 44, have 16% bigger armies and more dug-in Infantry (6.4 against 4.8).
- The critic is less sure in these games, but one side is often clearly ahead. It just does not finish.

## 5. What this means for fun

The goal is macro play that players cannot predict.

1. **The plans really are different, but unequal.** Since the plan decides so much, a player who draws `bastion` gets an easy game and one who draws `siege` a hard one, at the same difficulty setting. Bringing up the weakest plans is worth more than improving the best. The worst-plan half of the league score already pushes this way.
2. **There is little rock-paper-scissors.** Scouting a plan and answering it would be more interesting if more weaker plans beat a stronger one. The next briefing could reward beating a named stronger plan.
3. **Games are often settled halfway through.** Half of them have turned for good by 63% of their length. The remaining third is mostly finishing off.

For the bots, in order:

1. Take Derricks early and **defend or retake them**, rather than only capturing.
2. Never hold idle credits in the first three minutes. Turn them into Infantry.
3. When clearly ahead, attack. Trench plans need a finishing move.

I am **not** recommending a balance change from this. If you want longer uncertainty, what one Derrick pays (4 credits a second, on top of a base of about 10) is the number I would test first.

## Limits

- These are bots playing bots. People will make other mistakes, and may find counters the bots do not.
- A single game is partly chance. With 1 credit extra at 1:00, 42 of 600 games switched winner and 74 went to or from a timeout. Only averages mean anything here.
- Gifts were tested in 1v1 only. The recorded 2v2 games show the same pattern for plans and timing.
- I did not test gifts of position, such as better placed soldiers.
- `carbon_med`'s `ledger` and `skybaron` play almost the same, so there are really 14 plans.
