//! What the server sends to each kind of viewer must not change by accident.
//!
//! A match with random orders is encoded for players of both teams and for spectators, and hashes
//! of the encoded snapshots are compared with a committed file. This test uses `rts-skirmish`'s
//! portable `libm` overrides, so it does not depend on the host C math library. After an intended
//! change, run `UPDATE_GOLDEN=1 cargo test -p rts-server --test view_golden` and commit the file.

use std::fmt::Write;

use rts_proto::{ClientDeltaEncoder, ServerMessage, NO_PLAYER, OMNISCIENT_TEAM};
use rts_server::sim_adapter::extract_tick_data;
use rts_sim::digest::digest_of;
use rts_sim::types::Rng;
use rts_skirmish::assert_portable_math;
use rts_testkit::random_match::{crowded_match, random_command};
use rts_testkit::{assert_all_golden_portable, check_golden};

const TICKS: u32 = 1500;
/// `(player, team)` of each viewer, in a match of 4 players on 2 teams.
const VIEWERS: [(u8, u8); 5] = [
    (0, 0),
    (1, 1),
    (2, 0),
    (NO_PLAYER, 1),
    (NO_PLAYER, OMNISCIENT_TEAM),
];

struct Viewer {
    encoder: ClientDeltaEncoder,
    hash: u64,
    bytes: usize,
}

fn run_match(seed: u64) -> String {
    let mut world = crowded_match(seed, 4, 2);
    let mut rng = Rng::new(seed ^ 0xC0FFEE);
    let mut viewers = VIEWERS.map(|(player, team)| Viewer {
        encoder: ClientDeltaEncoder::new(player, team),
        hash: 0,
        bytes: 0,
    });
    let mut log = String::new();
    for tick in 1..=TICKS {
        if tick % 4 == 0 {
            let player = (rng.next_u32() % 4) as u8;
            let command = random_command(&world, &mut rng, player);
            world.apply_player_command(command);
        }
        world.step();
        let extracted = extract_tick_data(&world, &[0, 1]);
        for (i, viewer) in viewers.iter_mut().enumerate() {
            let team = viewer.encoder.viewer_team;
            let fow = extracted.team_fow.get(&team).map_or(&[][..], Vec::as_slice);
            // Reconnect each viewer now and then, because that has a code path of its own.
            let rejoins = tick % 400 == 50 * i as u32;
            if rejoins {
                viewer.encoder.reset_for_reconnect();
            }
            let message = if tick == 1 || rejoins {
                let mut baseline = viewer.encoder.build_baseline(&extracted.omniscient, fow);
                baseline.buildings.sort_by_key(|b| b.entity_id);
                ServerMessage::FullBaselineSnapshot(Box::new(baseline))
            } else {
                let mut delta = viewer.encoder.build_delta(&extracted.omniscient, fow);
                delta.buildings_created.sort_by_key(|b| b.entity_id);
                delta.buildings_updated.sort_by_key(|b| b.entity_id);
                ServerMessage::DeltaSnapshot(Box::new(delta))
            };
            let encoded = message.encode();
            viewer.bytes += encoded.len();
            viewer.hash = digest_of(&(viewer.hash, encoded));
        }
        if tick % 100 == 0 {
            write!(log, "tick {tick}").unwrap();
            for viewer in &viewers {
                write!(log, " {}:{:016x}", viewer.bytes, viewer.hash).unwrap();
            }
            log.push('\n');
        }
    }
    log
}

#[test]
fn golden_views() {
    assert_portable_math();
    let runs = std::thread::scope(|s| {
        [31, 32]
            .map(|seed| s.spawn(move || (seed, run_match(seed))))
            .map(|run| run.join().unwrap())
    });
    assert_all_golden_portable(runs.map(|(seed, log)| {
        let dir = env!("CARGO_MANIFEST_DIR");
        check_golden(format!("{dir}/tests/golden/views_{seed}.txt"), &log)
    }));
}
