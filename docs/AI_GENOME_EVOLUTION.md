# Genome Evolution for Competitor Bots

Status: in use by all five active bots. Rounds 10-27 used a genetic algorithm; from Round 28 a model of all games played chooses which genomes to play (see [The search](#the-search)). Sections not about the search date from the original design (`5ef671e`, end of Round 10).

## Summary

After the LLM workers finish a round, a script tunes each bot's numeric constants with an evolutionary search. No LLM is involved while it runs.

- Each bot declares up to 12 tunable constants, called genes, in `genes.rs` inside its own folder.
- The arena builds a bot by passing it a genome: a `&[f32]` with one value in `[0, 1]` per gene.
- The new `rts-arena evolve` command searches for a better genome. It keeps the result only if it beats the current genome on maps the search never saw.
- The winner is written to `genome.json` in the bot's folder and compiled in, so the tournament, server, browser game and Hall of Fame copies all use it.

The main constraint is noise, not the algorithm. A game score has a standard deviation of about 0.44, so 16 games measure a bot to only ±11 points. Most of this design is about spending a limited number of games well.

## Why it is worth doing

Workers already tune numbers by hand, with 8 evals per round:

- `sonnet_high`: "strike at 6 Tanks + power (5 if no armor seen) or 8 Tanks (was 3/2 or 5)". Its next idea is "team_scale 1.5 -> 1.2".
- `neon_high`: raising the combat dock threshold from 0.57 to 0.60–0.62 made results worse.
- `opus_med`: "Test launch thresholds (`base_need` 24, 3-4 Tanks)".

Each of those experiments costs tokens and is usually judged on 4–16 games. A script can run hundreds of games on the same question for free. The workers can then spend their effort on behavior, which a parameter search cannot invent.

## Where it fits in a round

| Step | Who | Tokens |
| :--- | :--- | :--- |
| 1. Edit bot code, and add, remove or re-range genes | LLM workers | as today |
| 2. Integrate all bots into one commit | coordinator | as today |
| 3. `scripts/evolve-round.sh <N>`: evolve all bots, sharing the cores | script | none |
| 4. FoW and APM tests with the evolved genomes, then commit | script | none |
| 5. Official tournament | coordinator | as today |

Every bot evolves against the same integrated commit. New genomes are applied together at the end, so the order in which bots are evolved does not matter.

Two token costs remain. Each bot needs a one-time port of its constants to genes. After that, workers read their short `genes.rs` and a report of at most 8 lines each round.

## Genome interface

New file `crates/rts-ai/src/gene.rs`. It is separate from the existing `BotGenome`, which is a fixed struct for the retired `current` bot.

```rust
pub struct Gene { pub name: &'static str, pub min: f32, pub max: f32, pub default: f32, pub integer: bool }

pub trait EvolvableBot: CompetitorBot + Sized + 'static {
    fn genes() -> &'static [Gene];          // default: none
    fn genome_json() -> &'static str;       // include_str!("genome.json")
    /// `genome[i]` is in `[0, 1]` and belongs to `genes()[i]`.
    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, genome: &[f32]) -> Self;
}

impl CompetitorId {
    pub fn genes(self) -> &'static [Gene];           // empty for a bot that has not adopted genes
    pub fn create_with_genome(self, player_id: u8, team_id: u8,
                              difficulty: BotDifficulty, genome: &[f32]) -> Box<dyn CompetitorBot>;
    // The existing `create()` keeps its signature and uses the bot's shipped genome.
}
```

A bot declares its genes once. The `genes!` macro generates the `Params` struct, the `GENES` table and `Params::decode(&[f32])`:

```rust
// competitors/sonnet_high/genes.rs
crate::gene::genes! {
    pub struct Params {
        /// Tanks required before a strike.
        strike_min_tanks: usize = 6, 3..=9;
        /// Tanks below this HP fraction go to the Factory to dock.
        dock_hp: f32 = 0.45, 0.25..=0.70;
        /// Ticks to regroup after breaking off a strike.
        regroup_ticks: u32 = 140, 60..=300;
    }
}
```

The bot decodes once in its constructor, stores `Params`, and reads `self.params.dock_hp` where the literal used to be. There is no per-tick cost.

Decoding rules:

- Values map linearly from `[0, 1]` to `[min, max]`. Integer genes are rounded.
- Out-of-range values are clamped. `NaN` gives the default.
- The encoded default decodes to exactly the default. Matches are deterministic, so porting literals to genes can be checked: `eval` must give the same score and tick count in every game before and after.
- A genome of the wrong length is a bug and panics.

### Choosing genes

- **Use 6–8 genes; 12 is the limit, enforced by a test.** In a simulation of the original algorithm, 24 genes gained less than a quarter as much as 8.
- Good genes are thresholds with a real trade-off: attack timing, retreat ratio, army mix, screen size, tech timing.
- Bad genes are engine facts (weapon range, footprint size), anything tied to the APM limit, and values that almost never matter.
- Choose ranges in which every value is playable. A narrow, sensible range is the best help the LLM can give the search.

## Storing the result

`competitors/<bot>/genome.json` is written only by the script and embedded with `include_str!`:

```json
{
  "round": 11,
  "genes": {
    "strike_min_tanks": { "default": 6.0, "value": 5.0 },
    "dock_hp":          { "default": 0.45, "value": 0.52 }
  }
}
```

It stores real values by name, not positions in `[0, 1]`, so it survives edits to `genes.rs`:

| Change by the LLM | Effect on load |
| :--- | :--- |
| Adds a gene | Uses the default in `genes.rs` |
| Removes a gene | Entry is ignored |
| Changes the range | Value is re-encoded and clamped |
| Changes the default | **The new default wins** and the evolved value is dropped |
| Bumps `fn genome_epoch() -> u32` | **All evolved entries are ignored** and every gene resets to its `genes.rs` default |

The last two rules prevent stale evolved values from masking behavioral edits: changing one default overrides that gene, and bumping `genome_epoch()` cleanly invalidates the whole `genome.json` after a major strategy rewrite. Evolution writes `"epoch": N` into `genome.json` and enforces a **`1.25 SE`** held-out acceptance gate, reporting separate 1v1 and 2v2 score deltas in `ai_arena/evolution/round_<N>/<bot>.txt`.

Hall of Fame snapshots copy the whole bot folder, so they keep their genome with no extra work.

## The search

### Fitness

Fitness is the mean score against the same opponents, in the same proportions, as the official tournament: the three other active bots, `hof:prev1` and `hof:prev2`, half in 1v1 and half in 2v2. Beating the parent head-to-head is not part of fitness. Round 9 matchups were circular (`carbon_med` beat `neon_high`, `sonnet_high` beat `carbon_med`, `neon_high` beat `sonnet_high`), so a genome that beats its parent may still do worse in the league.

The official field is now nine opponents: the four other active bots, `hof:prev1`, `hof:prev2`, `hof:boss`, `exp:flanker` and `exp:ambush`.

### What real games look like

Before Round 28, 24 genomes each of `neon_high`, `carbon_med` and `opus_med` played the same 18 games (1,296 games in all). Half the genomes were uniformly random, half were mutations of the shipped one.

| Source of variation | Standard deviation |
| :--- | :---: |
| Which map and opponent a game has | 22-35 points |
| Luck of one game, after removing that | 27-30 points |
| True score, from genome to genome | **2.5-4 points** |
| Error of a genome's mean over 18 games | **6.5-7 points** |

So the error of a block is about twice as large as the differences it should detect. A search that judges each genome on its own games mostly ranks luck.

### Rounds 10-27: genetic algorithm

16 genomes played one game per opponent and mode (18 games). The best 4 played the same games with sides swapped, survived, and bred 12 children by uniform crossover and Gaussian mutation. This ran for 4 generations, and the top genome went to the gate. Its good parts are kept: common games for all genomes of a step, seeds from the last round, fixed game counts, resumability and the held-out gate. Its weaknesses:

- 12 of 16 genomes were dropped after 18 games, and **their games were then forgotten**.
- Survivors were compared across generations although each generation's maps differ in difficulty.
- It could not tell genes that matter from genes that do not, so it mutated all of them alike.
- It sent the highest observed score to the gate, which is usually the luckiest one.

### Compared with the state of the art (2026)

| Approach | Finding | Used here |
| :--- | :--- | :--- |
| Noise-aware evolution strategies | They disagree: [Depth over Fidelity](https://arxiv.org/abs/2606.06555) (ICML 2026) says to handle uncertain ranks in the selection step rather than replay candidates; [AR-CMA-ES](https://arxiv.org/abs/2409.16757) (GECCO 2025) replays them adaptively | The first idea: genomes are picked by probability of being the best, and only promising ones play again. No CMA-ES, because 8 updates are too few to adapt a 12 x 12 covariance |
| [AS-CMA](https://arxiv.org/abs/2601.09594) (2026), compared with Bayesian optimization | Bayesian optimization needs fewer evaluations on smooth landscapes, but is much worse on rugged ones | A Gaussian process, with candidates bred from good genomes instead of a global optimizer, and a held-out gate in case the model is wrong |
| [Vanilla Bayesian optimization](https://arxiv.org/abs/2402.02229) (ICML 2024) | A plain Gaussian process suffices in high dimensions if its length-scale prior grows with the square root of the dimension | The same scaling |
| [Fishtest](https://official-stockfish.github.io/docs/fishtest-wiki/Fishtest-Mathematics.html) (Stockfish): SPSA tuning, then a sequential test of paired games | Needs far more games than we have, but separates tuning from a paired acceptance test | The paired gate stays |
| LLM code evolution (AlphaEvolve, [ShinkaEvolve](https://arxiv.org/abs/2509.19349)) | Searches programs, not constants | That is what the LLM workers do in each round |

### Loop

The model (`evolve/surrogate.rs`) is a Gaussian process with a Matern 5/2 kernel and one length scale per gene, written in plain Rust without new dependencies. It pools all games of the run, learns which genes matter, and estimates an offset for each block of maps. The noise level is measured from the games.

1. **Start** with 20 genomes: the current one, the defaults if different, up to 4 saved from the last round, and wide mutations of the current one.
2. **Play** one block: all 20 genomes play the same 9 games, one per opponent, half in 1v1 and half in 2v2. The next block swaps the modes.
3. **Fit** the model to every game so far.
4. **Breed** a pool of 300: the 20 best played genomes, and crossovers and mutations of the best 6 with steps of 0.05, 0.15 and 0.30.
5. **Pick** 19 of the pool, besides the current genome, by Thompson sampling: draw a random score function that fits the games, take the best genome under it, repeat. Repeat from step 2, for 8 blocks.
6. **Send to the gate** the genome with the highest expected lead over the current one *minus one standard deviation* of that estimate. If that is the current genome, the run ends without a gate.

A block tests more genomes with fewer games each than before. The model makes this work, because each game also says something about all similar genomes.

### Acceptance gate

The best genome and the current one each play 160 games on held-out seeds: 5 opponents × 2 modes × 8 seeds × 2 sides. The new genome is accepted if it leads by at least 1.25 standard errors. The standard error comes from the game-by-game differences. Otherwise the current genome stays. With nine opponents the gate has 288 games per genome.

### Seeds

| Use | Seeds |
| :--- | :--- |
| Search | `1_000_000 + round * 10_000 + ...` |
| Gate | `2_000_000 + round * 10_000 + ...` |
| Official tournament | `10_000 + n * 100 + ...` (unchanged; never used here) |

`EvalSuite::lookup_seed_defaults` treats every seed from 10,000 up as a round seed. It must check the new ranges first, or `trace` could replay an evolution game on the wrong map.

## What to expect

I measured these on this 4-core machine with the Round 10 binary, using `sonnet_high` in 16-game evals against `hof:prev1` and `carbon_med`:

- 1v1 costs about 6.3 CPU-seconds per game and 2v2 about 10.1.
- Current evals use only 2.5–3.0 of the 4 cores, because each small batch waits for its longest game. Putting a whole step in one parallel batch should recover most of that, for about 29 games per minute.
- The standard deviation of a 1v1 game score is 0.44.

### Simulated comparison

Both searches and the gate were simulated on three kinds of 12-gene landscapes (quadratic; smooth random; steps with interactions) with the noise measured above. "Shipped gain" is the true gain after the gate, averaged over accepted and rejected runs. Both use the same 2,016 games.

| Spread of true scores | Genetic algorithm | Model-guided search |
| :--- | :---: | :---: |
| 2 points | 0.2 | 0.4 |
| 3 points (closest to real games) | 0.7 | 1.2 |
| 6 points | 3.1 | 5.0 |

Each figure averages 240-1,200 simulated landscapes. **This compares algorithms; it does not predict real gains, and real games have not yet confirmed the advantage.** At the measured spread, a bot that is already tuned has little left to gain from its constants, so most runs should still end in a rejection.

### Round 28: first real run

All five candidates were rejected. The model had promised far more than the gate found:

| Bot | Promised lead | Lead at the gate |
| :--- | :---: | :---: |
| `neon_high` | +12.0 +/- 4.7 | -1.7 +/- 2.7 |
| `carbon_med` | +8.6 +/- 3.6 | -0.6 +/- 2.0 |
| `helium_high` | +11.2 +/- 3.8 | +2.2 +/- 2.1 |
| `opus_med` | +10.1 +/- 3.4 | -4.6 +/- 2.5 |
| `sonnet_high` | +8.2 +/- 3.3 | +0.7 +/- 2.2 |

The cause was the model's prior: it expected true scores to spread by 8 points. The 7,200 search games fit a spread of about 2 points best for four of the bots, which is no better than no spread at all, and about 6 for `helium_high`. The simulation shows the same fault (promised 8.5, true gain 1.2).

After the run the prior was lowered to 3 points, and the shipped genome now plays every block, because it is the reference for every lead and had played only 9 games. In the simulation the promised lead falls to 2.9 for about the same true gain. It is still optimistic, so **trust the gate, not the promised lead**. The corrected version has not yet played a real round.

If the next rounds are rejected too, the genes themselves are the limit: replace ones that do not matter, or widen ranges, before spending more games.

| Preset | Blocks | Games per bot (nine opponents) |
| :--- | :---: | :---: |
| `standard` | 8 | 2,016 |
| `long` | 16 | 3,456 |
| `overnight` (double gate) | 24 | 5,472 |

On a 16-core machine, `standard` takes about 48 minutes for all five bots.

### Pilot result (Round 10 `sonnet_high`, `standard`)

| Check | Default genes | Evolved | Lead |
| :--- | :---: | :---: | :---: |
| Gate (160 games each) | 72.3% | 77.4% | +5.1 ± 3.3 |
| `val` suite, 1v1 (120 games each) | 66.4% | 74.7% | +8.3 ± 4.2 |
| `val` suite, 2v2 (120 games each) | 68.1% | 81.5% | +13.5 ± 3.7 |

The `val` maps were used by neither the search nor the gate. The opponents were the same five throughout, so this does not show how the bot does against new ones.

The run took 64 minutes, not the estimated 38, on a machine that was also running browser tests. Allow about an hour per bot for `standard` when the machine is shared.

## Running it

Check first how long it will take on the machine at hand:

```bash
scripts/bench-evolve.sh                         # about 2 minutes on 4 cores, plus the build
scripts/bench-evolve.sh --seconds 180           # closer estimate
```

It plays real games on every core, then works out the schedule of the whole run from their lengths. The schedule matters on machines with many cores: they wait longer for the last games of each batch, so doubling the cores does not halve the time.

```bash
scripts/evolve-round.sh 11                      # all active bots, standard preset
scripts/evolve-round.sh 11 --preset overnight
scripts/evolve-round.sh 11 --bots sonnet_high
scripts/evolve-round.sh 11 --cores 3             # leave a core free
scripts/evolve-round.sh 11 --resume              # continue an interrupted run

# What the script runs; a bot does not play against itself:
rts-arena evolve --bots neon_high,carbon_med,opus_med,sonnet_high --round 11 --preset standard \
  --opponents bot:sonnet_high,bot:opus_med,bot:carbon_med,bot:neon_high,hof:prev1,hof:prev2

# Compare genomes by hand:
rts-arena eval --a bot:sonnet_high --b bot:sonnet_high@defaults
rts-arena eval --a bot:sonnet_high@path/to/genome.json --b hof:prev1
```

- **Compute:** the script takes the existing `/tmp/rts_arena_compute.lock`, so it should run after the workers finish.
- **Cores:** it plays one game per core; `--cores N` uses fewer. All bots evolve at once: cores go to the first bot, and later bots take whatever it leaves idle while waiting for the end of a batch. See the table below.
- **Reproducible:** the budget is counted in games, not minutes, and the random seed comes from the round and bot. The same commit gives the same genome, on any number of cores.
- **Resumable:** state is saved to `ai_arena/evolution/round_<N>/<bot>.json` after each block, including the score of every search game. `--resume` continues from it, using the binary the run was started with.
- **Crashes:** the `arena` build profile inherits `panic = "abort"`, so one bad genome would end the run. Set `panic = "unwind"` for that profile, catch the panic, and score the game 0.

Simulated time for a `standard` run, using game lengths measured on the 4-core machine:

| Cores | One bot | Four bots, one after another | Four bots at once |
| :---: | :---: | :---: | :---: |
| 4 | 39 min | 155 min | 154 min |
| 16 | 11 min | 42 min | 39 min |
| 32 | 6 min | 24 min | 20 min |
| 64 | 4.0 min | 16 min | 11 min |
| 128 | 3.4 min | 14 min | 6 min |

A single bot gains little beyond about 64 cores. There, spend the spare cores on more games with `--preset long` or `overnight`.

The report is short enough to paste into the next brief:

```text
sonnet_high R11: ACCEPTED  58.1% -> 63.4% (+5.3 +/- 5.0, 160 gate games each)
  strike_min_tanks 6 -> 5 | dock_hp 0.45 -> 0.52
  regroup_ticks 140 (unchanged)
  At range limit: none
```

"At range limit" tells the LLM that a range may be too narrow. The numbers above are only an example.

## Code changes

| File | Change |
| :--- | :--- |
| `rts-ai/src/gene.rs` | New: `Gene`, `genes!`, encode/decode, `genome.json` loading |
| `rts-ai/src/competitors/mod.rs` | `EvolvableBot`, `genes()`, `create_with_genome()` |
| `rts-ai/src/competitors/<bot>/` | `genes.rs`, `genome.json`, `Params` in the constructor (`sonnet_high` only so far; the others have a stub) |
| `rts-arena/src/policy.rs` | `bot:<id>@<path>` and `bot:<id>@defaults`, plus an in-memory genome spec |
| `rts-arena/src/runner.rs` | Seed ranges; run a flat list of games in one parallel batch |
| `rts-arena/src/evolve.rs` | New: search, gate, checkpoints, report |
| `rts-arena/src/evolve/search.rs`, `surrogate.rs` | Since Round 28: chooses genomes, and the model behind it |
| `rts-arena/src/evolve/cores.rs` | New: shares the cores between bots |
| `rts-arena/src/optimizer.rs`, `tune` command | Remove |
| `scripts/evolve-round.sh` | New |
| `scripts/bench-evolve.sh`, `rts-arena bench-evolve` | New: predicts games per minute on this machine |
| `scripts/evolve-common.sh` | New: bot list and build shared by the two scripts |
| `docs/WORKER_PLAYBOOK.md` | How to pick genes; "do not spend evals on a number that could be a gene" |

`tune` should go because it is misleading as well as unused by the league: `tune --base bot:<id>` silently tunes the default `BotGenome` instead of the named bot.

### Tests

- Default, minimum, maximum, out-of-range and `NaN` values decode correctly for every gene of every bot.
- Loading `genome.json` handles added, removed, re-ranged and re-defaulted genes.
- The existing FoW and APM test covers shipped genomes through `create()`. Add a run with every gene at 0 and another with every gene at 1.
- The search finds the peak of a synthetic noisy function, and gives the same result twice for one seed.

## Rollout

1. **Interface and pilot.** Add `gene.rs`, the arena specs and batched games. Port 8 constants of `sonnet_high`, the Round 10 champion, which has the fewest numeric literals of the four (193 decimals, against 718–1,565). Confirm its games are unchanged.
2. **Evolve the pilot.** Add `evolve` and run the `overnight` preset once on `sonnet_high`. Check the result on `--suite val`, which neither the search nor the gate uses.
3. **All bots.** If the pilot looks sound, have each worker port 6–8 genes as part of its next round, then turn on `evolve-round.sh`.
4. **Review after three rounds.** If fewer than 1 in 4 runs is accepted, raise the budget or stop.

## Open questions

- **Which preset should be the default?** It starts as `standard`. More games helped more than any other setting I simulated, so use `overnight` when a round can wait until morning.
- **Can games run faster?** The runner builds a `BotObservation` for every bot on every tick, although at least `sonnet_high`, `neon_high` and `carbon_med` act only every 6 ticks. Skipping the unused ones may be a cheap gain. I could not profile it, because `perf` is disabled on this machine, so measure before building on it.
- **Separate 1v1 and 2v2 genomes?** Several bots already use different rules for each mode. Start with one shared genome. Splitting it halves the games behind each decision, so wait until a report shows the modes pulling in opposite directions.
