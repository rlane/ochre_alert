//! Golden bot games: each bot must keep issuing exactly the committed orders.
//!
//! Use these to show that a refactor did not change how a bot plays. Simulation and balance
//! changes alter them too; regenerate with `UPDATE_GOLDEN=1 cargo test -p rts-ai --test golden`.

use std::fmt::Write;

use rts_ai::{BotDifficulty, BotProfile};
use rts_sim::digest::digest_of;
use rts_sim::{MatchConfig, World};
use rts_testkit::{assert_all_golden, check_golden};

const TICKS: u32 = 4000;
const LOG_INTERVAL_TICKS: u32 = 250;

/// The bot under test plays both sides, so one game shows it winning and losing.
fn play(profile: BotProfile, seed: u64, difficulty: BotDifficulty) -> String {
    let mut cfg = MatchConfig::skirmish_1v1(seed);
    // Extra income brings the later stages of a match within reach of a short test.
    cfg.passive_income_per_sec = 45.0;
    let mut world = World::new_match(cfg);
    let mut bots = [0, 1].map(|p| profile.instantiate(p, p, difficulty));

    let mut log = format!("seed {seed} {difficulty:?}\n");
    let mut orders = [(0u32, 0u64); 2];
    while world.tick < TICKS && world.winner_team().is_none() {
        for (bot, (count, digest)) in bots.iter_mut().zip(&mut orders) {
            for cmd in bot.think_player_commands(&world) {
                *count += 1;
                *digest = digest_of(&(*digest, world.tick, &cmd));
                world.apply_player_command(cmd);
            }
        }
        world.step();
        if world.tick.is_multiple_of(LOG_INTERVAL_TICKS) {
            let [(n0, d0), (n1, d1)] = orders;
            let tick = world.tick;
            writeln!(log, "tick {tick} orders={n0},{n1} digest={d0:016x},{d1:016x}").unwrap();
        }
    }
    writeln!(log, "ended at tick {}: {:?}", world.tick, world.match_status).unwrap();
    log
}

#[test]
fn golden_bot_orders() {
    let profiles = BotProfile::enabled_profiles();
    assert_eq!(profiles.len(), BotProfile::ALL.len(), "golden files cover the full roster");
    assert_all_golden(std::thread::scope(|s| {
        let runs: Vec<_> = profiles
            .into_iter()
            .map(|p| {
                s.spawn(move || {
                    let log = play(p, 7, BotDifficulty::Hard) + &play(p, 8, BotDifficulty::Easy);
                    let dir = env!("CARGO_MANIFEST_DIR");
                    check_golden(format!("{dir}/tests/golden/{}.txt", p.id()), &log)
                })
            })
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect::<Vec<_>>()
    }));
}
