//! Checks that commands survive the way from one player's client to the server's simulation.

use rts_proto::{NetCommand, WireReader, WireWriter};
use rts_sim::types::{BuildingKind, MatchConfig, UnitKind};
use rts_sim::{PlayerCommand, World};

const PLAYER: u8 = 1;

/// At least one of each command that the server can receive, apart from the special cases below.
fn samples(engineer: u32) -> Vec<PlayerCommand> {
    let player_id = PLAYER;
    let ids = || vec![7, 70_000];
    let (x, z) = (12.5, 200.25);
    let mut samples = vec![
        PlayerCommand::Stop {
            player_id,
            unit_ids: ids(),
        },
        PlayerCommand::Ungarrison {
            player_id,
            building_id: 502,
        },
        PlayerCommand::QueueUnit {
            player_id,
            building_id: 506,
            kind: UnitKind::Tank,
        },
        PlayerCommand::CancelQueue {
            player_id,
            building_id: 507,
            slot: 2,
        },
        // Cancels the building itself.
        PlayerCommand::CancelQueue {
            player_id,
            building_id: 507,
            slot: usize::MAX,
        },
        PlayerCommand::SetRally {
            player_id,
            building_id: 508,
            x,
            z,
        },
        PlayerCommand::EjectDocked {
            player_id,
            building_id: 511,
        },
        PlayerCommand::ArtilleryCall { player_id, x, z },
        PlayerCommand::SmokeCall { player_id, x, z },
        PlayerCommand::EngineerAutoMode {
            player_id,
            engineer_ids: vec![engineer],
            auto_repair: true,
            auto_reclaim: true,
            reclaim_center_x: x,
            reclaim_center_z: z,
            reclaim_radius: 20.0,
        },
    ];
    for enable in [None, Some(true), Some(false)] {
        samples.push(PlayerCommand::HoldFire {
            player_id,
            unit_ids: ids(),
            enable,
        });
    }
    for shift_queue in [false, true] {
        samples.extend([
            PlayerCommand::Move {
                player_id,
                unit_ids: ids(),
                x,
                z,
                shift_queue,
            },
            PlayerCommand::FormationMove {
                player_id,
                unit_ids: ids(),
                center_x: x,
                center_z: z,
                facing_rad: 1.5,
                spacing: -4.0,
                shift_queue,
            },
            PlayerCommand::AttackEntity {
                player_id,
                unit_ids: ids(),
                target_id: 80_000,
                shift_queue,
            },
            PlayerCommand::Garrison {
                player_id,
                unit_ids: ids(),
                building_id: 501,
                shift_queue,
            },
            PlayerCommand::BuildOrder {
                player_id,
                engineer_id: 7,
                kind: BuildingKind::Helipad,
                x,
                z,
                shift_queue,
            },
            PlayerCommand::RepairOrAssist {
                player_id,
                engineer_ids: ids(),
                building_id: 503,
                shift_queue,
            },
            PlayerCommand::CollectScrap {
                player_id,
                engineer_ids: ids(),
                scrap_id: 504,
                x,
                z,
                radius: 24.0,
                shift_queue,
            },
            PlayerCommand::HelipadReload {
                player_id,
                heli_ids: ids(),
                helipad_id: 505,
                shift_queue,
            },
            PlayerCommand::RepairUnit {
                player_id,
                engineer_ids: ids(),
                unit_id: 509,
                shift_queue,
            },
            PlayerCommand::RepairAtBuilding {
                player_id,
                unit_ids: ids(),
                building_id: 510,
                shift_queue,
            },
            PlayerCommand::LoadTransport {
                player_id,
                unit_ids: ids(),
                target_id: 512,
                shift_queue,
            },
            PlayerCommand::UnloadTransport {
                player_id,
                unit_ids: ids(),
                here: shift_queue,
                x,
                z,
                shift_queue,
            },
        ]);
        for enable in [None, Some(true), Some(false)] {
            samples.push(PlayerCommand::Fortify {
                player_id,
                unit_ids: ids(),
                enable,
                shift_queue,
            });
        }
    }
    samples
}

/// If this doesn't compile, there is a new command: add it to `samples` too.
fn is_sampled(command: &PlayerCommand) -> bool {
    match command {
        PlayerCommand::Move { .. }
        | PlayerCommand::FormationMove { .. }
        | PlayerCommand::AttackEntity { .. }
        | PlayerCommand::Stop { .. }
        | PlayerCommand::Fortify { .. }
        | PlayerCommand::Garrison { .. }
        | PlayerCommand::Ungarrison { .. }
        | PlayerCommand::BuildOrder { .. }
        | PlayerCommand::RepairOrAssist { .. }
        | PlayerCommand::CollectScrap { .. }
        | PlayerCommand::EngineerAutoMode { .. }
        | PlayerCommand::HelipadReload { .. }
        | PlayerCommand::QueueUnit { .. }
        | PlayerCommand::CancelQueue { .. }
        | PlayerCommand::SetRally { .. }
        | PlayerCommand::HoldFire { .. }
        | PlayerCommand::RepairUnit { .. }
        | PlayerCommand::RepairAtBuilding { .. }
        | PlayerCommand::EjectDocked { .. }
        | PlayerCommand::ArtilleryCall { .. }
        | PlayerCommand::SmokeCall { .. }
        | PlayerCommand::LoadTransport { .. }
        | PlayerCommand::UnloadTransport { .. } => true,
        // Sent as `Move`, and as a message of its own.
        PlayerCommand::AttackMove { .. } | PlayerCommand::MapPing { .. } => false,
    }
}

fn through_the_wire(command: &PlayerCommand, world: &mut World) -> PlayerCommand {
    let mut last = None;
    for (flags, sent) in NetCommand::from_player_command(command) {
        let mut w = WireWriter::with_capacity(64);
        sent.encode(&mut w);
        let bytes = w.into_bytes();
        let received = NetCommand::decode(&mut WireReader::new(&bytes)).expect("decodes");
        assert_eq!(received, sent);
        for command in received.to_player_commands(PLAYER, flags, world) {
            world.apply_player_command(command.clone());
            last = Some(command);
        }
    }
    last.expect("at least one command arrives")
}

#[test]
fn every_command_arrives_as_it_was_sent() {
    let mut world = World::new_match(MatchConfig::symmetric(1, 2, 2));
    let engineer = (0..world.units.len())
        .find(|&i| {
            world.units.owner[i] == PLAYER && world.units.kind[i] == UnitKind::Engineer as u8
        })
        .map(|i| world.units.ids[i])
        .expect("each player starts with an engineer");
    for command in samples(engineer) {
        assert!(is_sampled(&command));
        assert_eq!(through_the_wire(&command, &mut world), command);
    }
}

#[test]
fn attack_moves_arrive_as_moves() {
    let mut world = World::new_match(MatchConfig::symmetric(1, 2, 2));
    let sent = PlayerCommand::AttackMove {
        player_id: PLAYER,
        unit_ids: vec![7],
        x: 1.0,
        z: 2.0,
        shift_queue: true,
    };
    let arrived = PlayerCommand::Move {
        player_id: PLAYER,
        unit_ids: vec![7],
        x: 1.0,
        z: 2.0,
        shift_queue: true,
    };
    assert_eq!(through_the_wire(&sent, &mut world), arrived);
}

#[test]
fn unknown_kinds_are_ignored() {
    let world = World::new_match(MatchConfig::symmetric(1, 2, 2));
    let build = NetCommand::BuildOrder {
        engineer_id: 1,
        building_kind: 99,
        x: 1.0,
        z: 1.0,
    };
    let queue = NetCommand::QueueUnit {
        building_id: 1,
        unit_kind: 99,
        count: 1,
    };
    assert!(build.to_player_commands(PLAYER, 0, &world).is_empty());
    assert!(queue.to_player_commands(PLAYER, 0, &world).is_empty());
}
