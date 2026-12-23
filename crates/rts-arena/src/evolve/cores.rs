//! Shares the cores between bots that evolve at the same time.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::panic::resume_unwind;
use std::sync::{mpsc, Condvar, Mutex};
use std::thread;

use super::{evolution_map, Case, Play};

/// Plays one game for the bot with this index.
type PlayGame<'a> = dyn Fn(usize, &[f32], Case) -> f32 + Sync + 'a;

/// Earlier bots first, so later ones only use cores the earlier ones leave idle. Then the longest
/// games, so that few cores wait at the end of a batch. Then first come, first served.
pub type Priority = (Reverse<usize>, u8, u32, Reverse<u64>);

/// Order of a game in the queue; the highest goes first. `added` counts the games queued so far.
pub fn priority(bot: usize, case: Case, added: u64) -> Priority {
    let (players, map_size) = (case.mode.player_count(), evolution_map(case.seed).1);
    (Reverse(bot), players, map_size, Reverse(added))
}

struct Game {
    priority: Priority,
    bot: usize,
    genome: Vec<f32>,
    case: Case,
    index: usize,
    result: mpsc::Sender<(usize, f32)>,
}

impl PartialEq for Game {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority
    }
}
impl Eq for Game {}
impl PartialOrd for Game {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Game {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.priority.cmp(&other.priority)
    }
}

#[derive(Default)]
struct Queue {
    games: BinaryHeap<Game>,
    added: u64,
    closed: bool,
}

#[derive(Default)]
struct Cores {
    queue: Mutex<Queue>,
    changed: Condvar,
}

impl Cores {
    fn work(&self, play: &PlayGame) {
        loop {
            let mut queue = self.queue.lock().unwrap();
            let game = loop {
                if let Some(game) = queue.games.pop() {
                    break game;
                }
                if queue.closed {
                    return;
                }
                queue = self.changed.wait(queue).unwrap();
            };
            drop(queue);
            let score = play(game.bot, &game.genome, game.case);
            // Fails only if the bot's thread has panicked, which `share_cores` reports.
            let _ = game.result.send((game.index, score));
        }
    }

    /// Plays the games of one bot and returns the scores in job order.
    fn run_batch(&self, bot: usize, jobs: &[(&[f32], Case)]) -> Vec<f32> {
        let (sender, results) = mpsc::channel();
        let mut queue = self.queue.lock().unwrap();
        for (index, &(genome, case)) in jobs.iter().enumerate() {
            let added = queue.added;
            queue.added += 1;
            queue.games.push(Game {
                priority: priority(bot, case, added),
                bot,
                genome: genome.to_vec(),
                case,
                index,
                result: sender.clone(),
            });
        }
        drop(queue);
        drop(sender);
        self.changed.notify_all();
        let mut scores = vec![None; jobs.len()];
        for (index, score) in results {
            scores[index] = Some(score);
        }
        let score = |s: Option<f32>| s.expect("every game reports a score");
        scores.into_iter().map(score).collect()
    }
}

/// Runs `evolve_bot` for every bot at once and returns their results in order. All games go
/// through `play` on `threads` threads. The scores a bot sees do not depend on `threads` or on
/// the other bots.
pub fn share_cores<T: Send>(
    threads: usize,
    bots: usize,
    play: &PlayGame,
    evolve_bot: impl Fn(usize, &Play) -> T + Sync,
) -> Vec<T> {
    let cores = Cores::default();
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| cores.work(play));
        }
        let (cores, evolve_bot) = (&cores, &evolve_bot);
        let bots: Vec<_> = (0..bots)
            .map(|bot| scope.spawn(move || evolve_bot(bot, &|jobs| cores.run_batch(bot, jobs))))
            .collect();
        let results: Vec<_> = bots.into_iter().map(|b| b.join()).collect();
        // Close the queue even after a panic, or the scope would wait for the workers forever.
        cores.queue.lock().unwrap().closed = true;
        cores.changed.notify_all();
        results
            .into_iter()
            .map(|r| r.unwrap_or_else(|panic| resume_unwind(panic)))
            .collect()
    })
}
