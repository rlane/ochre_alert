## The goal of this round: game plans

Human players enjoy these bots, but learn them after a few matches, because each bot always plays the same way. So this round is not about tuning. **Give your bot three plans that a player experiences as three different opponents.** Read section 2a of `docs/WORKER_PLAYBOOK.md` first. `crates/rts-ai/src/competitors/neon_high/` (`plans.rs`, `rush.rs`, `air.rs`) shows how plans are wired up; use the wiring, not its ideas.

1. **Keep your present play as the first plan**, with exactly the same orders as before. It is your strongest asset, and `final-check` compares it with the old version.
2. **Think of three or four new plans before you write any code.** Note for each what the enemy sees in the first five minutes, how it wins, and what beats it. Build the two that differ most from your present play and from each other. Write the ideas that you did not build into `NOTES.md` for later rounds.
3. **Go for a different opening and a different way to win**, not for other thresholds. Good plans differ in which building comes first, what the army is made of, when the first attack comes, and where it goes. A plan needs its own modules or branches where it decides differently, and shares everything else.
4. **Commit to the plan.** It decides the first five minutes. After that the bot may adapt, but must not drift back to the first plan as soon as something goes wrong.
5. **Make it strong.** Your league score includes your worst plan, so a plan that is only there for show costs you. `trace --a bot:<bot>#<plan>` is free: watch the plan do what you intended before you spend games on it. Then `plans --mode both`, and `ab --plan <name>` for changes to one plan.
6. **Give each plan away** in the first thought of the match (tag `plan_<name>`, in your persona), and write lines for its key moments.

**Starting points, by bot.** You know your bot best; use something better if you have it.
- `carbon_med`: an oil boom (many early Engineers, guarded Derricks, then an army that the enemy cannot afford), or the opposite: the first few Tanks leave at once to hunt Engineers and Derricks.
- `helium_high`: air cavalry (Helipad first, Helicopters land Infantry and Engineers behind the enemy), or a war of raids on Derricks without a front line.
- `opus_med`: a siege (garrisoned houses and dug-in Infantry close to the enemy, covered by artillery), or an early air strike before the enemy has Bazookas in place.
- `sonnet_high`: an early combined push behind smoke with the first Tanks, or guerrillas that ambush from forests and never stand and fight. It also sits at full supply without finishing an enemy that has a third of its income; whatever the plan, it must know how to end a match.
- `neon_high`: has three plans already. `air` is much weaker than the others (about 50% against 66% and 72% in earlier tests). Make it good, or replace it with something better. Then make `ambush` and `rush` harder to read or to counter.

**Limits of this round** (they replace the usual ones): **1,024 games**, **3 free `final-check`s**, **up to 80 minutes** and about 60 turns. New files may be written whole. The line cap is 4,500 + 500 for each plan after the first (5,500 with three plans), without `thoughts.rs`; `test` fails above it.
