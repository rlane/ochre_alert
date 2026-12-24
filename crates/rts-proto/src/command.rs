//! Commands from players to the server: the body of `0x03 PlayerCommand` frames.
//!
//! To add a command, add it to `rts_sim::PlayerCommand`, to the table in `net_commands!` below, and
//! to both conversions between the two. The compiler finds the conversions, and the tests in
//! `tests/commands.rs` check that nothing gets lost in them. The web client's side of the table is
//! `web/src/net/commandWire.ts`, which `tests/wire_golden.rs` checks.

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::{PlayerCommand, World};
use serde::{Deserialize, Serialize};

use crate::codec::{ProtoError, WireReader, WireWriter};

/// Command flag: shift-queue this command after currently queued orders.
pub const NET_CMD_FLAG_SHIFT_QUEUE: u8 = 0x01;

const MAX_CMD_UNITS: usize = 512;

/// `CollectScrap` has no radius on the wire; it only matters without a specific pile.
const COLLECT_SCRAP_RADIUS: f32 = 24.0;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FortifyMode {
    Toggle = 0,
    Fortify = 1,
    Unfortify = 2,
}

impl FortifyMode {
    pub fn from_u8(v: u8) -> Result<Self, ProtoError> {
        match v {
            0 => Ok(Self::Toggle),
            1 => Ok(Self::Fortify),
            2 => Ok(Self::Unfortify),
            _ => Err(ProtoError::InvalidEnumValue("FortifyMode", v)),
        }
    }

    /// `None` means toggle, as in [`PlayerCommand`].
    fn from_enable(enable: Option<bool>) -> Self {
        match enable {
            None => Self::Toggle,
            Some(true) => Self::Fortify,
            Some(false) => Self::Unfortify,
        }
    }

    fn to_enable(self) -> Option<bool> {
        match self {
            Self::Toggle => None,
            Self::Fortify => Some(true),
            Self::Unfortify => Some(false),
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoldFireMode {
    Toggle = 0,
    Enable = 1,
    Disable = 2,
}

impl HoldFireMode {
    pub fn from_u8(v: u8) -> Result<Self, ProtoError> {
        match v {
            0 => Ok(Self::Toggle),
            1 => Ok(Self::Enable),
            2 => Ok(Self::Disable),
            _ => Err(ProtoError::InvalidEnumValue("HoldFireMode", v)),
        }
    }

    /// `None` means toggle, as in [`PlayerCommand`].
    fn from_enable(enable: Option<bool>) -> Self {
        match enable {
            None => Self::Toggle,
            Some(true) => Self::Enable,
            Some(false) => Self::Disable,
        }
    }

    fn to_enable(self) -> Option<bool> {
        match self {
            Self::Toggle => None,
            Self::Enable => Some(true),
            Self::Disable => Some(false),
        }
    }
}

/// How a field of a command is written.
trait WireField: Sized {
    fn write(&self, w: &mut WireWriter);
    fn read(r: &mut WireReader<'_>) -> Result<Self, ProtoError>;
}

macro_rules! wire_field {
    ($type:ty, $write:expr, $read:expr) => {
        impl WireField for $type {
            fn write(&self, w: &mut WireWriter) {
                $write(w, self);
            }
            fn read(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
                $read(r)
            }
        }
    };
}

wire_field!(
    u8,
    |w: &mut WireWriter, v: &u8| w.write_u8(*v),
    WireReader::read_u8
);
wire_field!(
    u32,
    |w: &mut WireWriter, v: &u32| w.write_u32(*v),
    WireReader::read_u32
);
wire_field!(
    f32,
    |w: &mut WireWriter, v: &f32| w.write_f32(*v),
    WireReader::read_f32
);
wire_field!(
    bool,
    |w: &mut WireWriter, v: &bool| w.write_bool(*v),
    WireReader::read_bool
);
wire_field!(
    Vec<u32>,
    |w: &mut WireWriter, v: &Vec<u32>| w.write_u32_vec(v),
    |r: &mut WireReader<'_>| r.read_u32_vec(MAX_CMD_UNITS)
);
wire_field!(
    FortifyMode,
    |w: &mut WireWriter, v: &FortifyMode| w.write_u8(*v as u8),
    |r: &mut WireReader<'_>| FortifyMode::from_u8(r.read_u8()?)
);
wire_field!(
    HoldFireMode,
    |w: &mut WireWriter, v: &HoldFireMode| w.write_u8(*v as u8),
    |r: &mut WireReader<'_>| HoldFireMode::from_u8(r.read_u8()?)
);

/// Defines [`NetCommand`] with its encoder and decoder. Each command is written as its opcode and
/// then its fields in this order.
macro_rules! net_commands {
    ($(
        $(#[$doc:meta])*
        $opcode:literal $name:ident { $($field:ident: $type:ty),* $(,)? }
    )*) => {
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        pub enum NetCommand {
            $( $(#[$doc])* $name { $($field: $type),* }, )*
        }

        impl NetCommand {
            pub fn encode(&self, w: &mut WireWriter) {
                match self {
                    $( Self::$name { $($field),* } => {
                        w.write_u8($opcode);
                        $( $field.write(w); )*
                    } )*
                }
            }

            pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
                match r.read_u8()? {
                    $( $opcode => Ok(Self::$name { $($field: WireField::read(r)?),* }), )*
                    LEGACY_ATTACK_MOVE => Ok(Self::Move {
                        unit_ids: WireField::read(r)?,
                        x: WireField::read(r)?,
                        z: WireField::read(r)?,
                    }),
                    other => Err(ProtoError::InvalidOpcode(other)),
                }
            }
        }
    };
}

/// Old replays have this; units now always fire while moving, so it is the same as `Move`.
const LEGACY_ATTACK_MOVE: u8 = 0x03;

net_commands! {
    0x01 Move { unit_ids: Vec<u32>, x: f32, z: f32 }
    0x02 FormationMove { unit_ids: Vec<u32>, x: f32, z: f32, facing_rad: f32, spacing: f32 }
    0x04 AttackEntity { unit_ids: Vec<u32>, target_entity_id: u32 }
    0x05 Stop { unit_ids: Vec<u32> }
    0x06 Fortify { unit_ids: Vec<u32>, mode: FortifyMode }
    0x07 Garrison { unit_ids: Vec<u32>, building_id: u32 }
    0x08 Ungarrison { building_id: u32 }
    0x09 BuildOrder { engineer_id: u32, building_kind: u8, x: f32, z: f32 }
    0x0A RepairOrAssist { engineer_ids: Vec<u32>, building_id: u32 }
    /// `scrap_id` 0 means any scrap near `(x, z)`.
    0x0B CollectScrap { engineer_ids: Vec<u32>, scrap_id: u32, x: f32, z: f32 }
    0x0C ToggleAutoRepair { engineer_ids: Vec<u32>, enabled: bool }
    0x0D ToggleAreaCollect {
        engineer_ids: Vec<u32>,
        enabled: bool,
        center_x: f32,
        center_z: f32,
        radius: f32,
    }
    /// `helipad_id` 0 means the nearest.
    0x0E HelipadReload { unit_ids: Vec<u32>, helipad_id: u32 }
    0x0F QueueUnit { building_id: u32, unit_kind: u8, count: u8 }
    0x10 CancelQueue { building_id: u32, slot_index: u8 }
    /// Cancels the construction of a building.
    0x11 CancelBuilding { building_id: u32 }
    /// `target_entity_id` is not used.
    0x12 SetRally { building_id: u32, x: f32, z: f32, target_entity_id: u32 }
    0x13 HoldFire { unit_ids: Vec<u32>, mode: HoldFireMode }
    /// Engineers repair a tank in the field, up to half of its health.
    0x14 RepairUnit { engineer_ids: Vec<u32>, target_unit_id: u32 }
    /// Tanks dock at a factory, or helicopters at a helipad. `building_id` 0 means the nearest.
    0x15 RepairAtBuilding { unit_ids: Vec<u32>, building_id: u32 }
    0x16 EjectDocked { building_id: u32 }
    0x17 ArtilleryCall { x: f32, z: f32 }
    0x18 SmokeCall { x: f32, z: f32 }
    /// Infantry and engineers board helicopters. `target_id` 0 means only those in `unit_ids`.
    0x19 LoadTransport { unit_ids: Vec<u32>, target_id: u32 }
    /// With `here`, each helicopter lands where it is, and `(x, z)` is not used.
    0x1A UnloadTransport { unit_ids: Vec<u32>, here: bool, x: f32, z: f32 }
}

impl NetCommand {
    /// Converts a `rts_sim::PlayerCommand` into one or more `(flags, NetCommand)` wire payloads
    /// so AI clients (e.g. `rts-soak`) can send `rts-ai` decisions directly over WebSockets.
    pub fn from_player_command(cmd: &PlayerCommand) -> Vec<(u8, Self)> {
        let flag = |shift: bool| if shift { NET_CMD_FLAG_SHIFT_QUEUE } else { 0 };
        match cmd {
            PlayerCommand::Move {
                unit_ids,
                x,
                z,
                shift_queue,
                ..
            }
            | PlayerCommand::AttackMove {
                unit_ids,
                x,
                z,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::Move {
                    unit_ids: unit_ids.clone(),
                    x: *x,
                    z: *z,
                },
            )],
            PlayerCommand::FormationMove {
                unit_ids,
                center_x,
                center_z,
                facing_rad,
                spacing,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::FormationMove {
                    unit_ids: unit_ids.clone(),
                    x: *center_x,
                    z: *center_z,
                    facing_rad: *facing_rad,
                    spacing: *spacing,
                },
            )],
            PlayerCommand::AttackEntity {
                unit_ids,
                target_id,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::AttackEntity {
                    unit_ids: unit_ids.clone(),
                    target_entity_id: *target_id,
                },
            )],
            PlayerCommand::Stop { unit_ids, .. } => vec![(
                0,
                Self::Stop {
                    unit_ids: unit_ids.clone(),
                },
            )],
            PlayerCommand::Fortify {
                unit_ids,
                enable,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::Fortify {
                    unit_ids: unit_ids.clone(),
                    mode: FortifyMode::from_enable(*enable),
                },
            )],
            PlayerCommand::Garrison {
                unit_ids,
                building_id,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::Garrison {
                    unit_ids: unit_ids.clone(),
                    building_id: *building_id,
                },
            )],
            PlayerCommand::Ungarrison { building_id, .. } => vec![(
                0,
                Self::Ungarrison {
                    building_id: *building_id,
                },
            )],
            PlayerCommand::BuildOrder {
                engineer_id,
                kind,
                x,
                z,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::BuildOrder {
                    engineer_id: *engineer_id,
                    building_kind: *kind as u8,
                    x: *x,
                    z: *z,
                },
            )],
            PlayerCommand::RepairOrAssist {
                engineer_ids,
                building_id,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::RepairOrAssist {
                    engineer_ids: engineer_ids.clone(),
                    building_id: *building_id,
                },
            )],
            PlayerCommand::CollectScrap {
                engineer_ids,
                scrap_id,
                x,
                z,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::CollectScrap {
                    engineer_ids: engineer_ids.clone(),
                    scrap_id: *scrap_id,
                    x: *x,
                    z: *z,
                },
            )],
            PlayerCommand::EngineerAutoMode {
                engineer_ids,
                auto_repair,
                auto_reclaim,
                reclaim_center_x,
                reclaim_center_z,
                reclaim_radius,
                ..
            } => vec![
                (
                    0,
                    Self::ToggleAutoRepair {
                        engineer_ids: engineer_ids.clone(),
                        enabled: *auto_repair,
                    },
                ),
                (
                    0,
                    Self::ToggleAreaCollect {
                        engineer_ids: engineer_ids.clone(),
                        enabled: *auto_reclaim,
                        center_x: *reclaim_center_x,
                        center_z: *reclaim_center_z,
                        radius: *reclaim_radius,
                    },
                ),
            ],
            PlayerCommand::HelipadReload {
                heli_ids,
                helipad_id,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::HelipadReload {
                    unit_ids: heli_ids.clone(),
                    helipad_id: *helipad_id,
                },
            )],
            PlayerCommand::QueueUnit {
                building_id, kind, ..
            } => vec![(
                0,
                Self::QueueUnit {
                    building_id: *building_id,
                    unit_kind: *kind as u8,
                    count: 1,
                },
            )],
            PlayerCommand::CancelQueue {
                building_id, slot, ..
            } => {
                if *slot == usize::MAX {
                    vec![(
                        0,
                        Self::CancelBuilding {
                            building_id: *building_id,
                        },
                    )]
                } else {
                    vec![(
                        0,
                        Self::CancelQueue {
                            building_id: *building_id,
                            slot_index: (*slot).min(u8::MAX as usize) as u8,
                        },
                    )]
                }
            }
            PlayerCommand::SetRally {
                building_id, x, z, ..
            } => vec![(
                0,
                Self::SetRally {
                    building_id: *building_id,
                    x: *x,
                    z: *z,
                    target_entity_id: 0,
                },
            )],
            PlayerCommand::HoldFire {
                unit_ids, enable, ..
            } => vec![(
                0,
                Self::HoldFire {
                    unit_ids: unit_ids.clone(),
                    mode: HoldFireMode::from_enable(*enable),
                },
            )],
            PlayerCommand::RepairUnit {
                engineer_ids,
                unit_id,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::RepairUnit {
                    engineer_ids: engineer_ids.clone(),
                    target_unit_id: *unit_id,
                },
            )],
            PlayerCommand::RepairAtBuilding {
                unit_ids,
                building_id,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::RepairAtBuilding {
                    unit_ids: unit_ids.clone(),
                    building_id: *building_id,
                },
            )],
            PlayerCommand::EjectDocked { building_id, .. } => vec![(
                0,
                Self::EjectDocked {
                    building_id: *building_id,
                },
            )],
            PlayerCommand::ArtilleryCall { x, z, .. } => {
                vec![(0, Self::ArtilleryCall { x: *x, z: *z })]
            }
            PlayerCommand::SmokeCall { x, z, .. } => vec![(0, Self::SmokeCall { x: *x, z: *z })],
            PlayerCommand::LoadTransport {
                unit_ids,
                target_id,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::LoadTransport {
                    unit_ids: unit_ids.clone(),
                    target_id: *target_id,
                },
            )],
            PlayerCommand::UnloadTransport {
                unit_ids,
                here,
                x,
                z,
                shift_queue,
                ..
            } => vec![(
                flag(*shift_queue),
                Self::UnloadTransport {
                    unit_ids: unit_ids.clone(),
                    here: *here,
                    x: *x,
                    z: *z,
                },
            )],
            // Team map pings travel over dedicated `0x04 ClientMessage::TeamPing` frames
            // (see `ClientMessage::from_player_command`), not inside `0x03 PlayerCommand`.
            PlayerCommand::MapPing { .. } => Vec::new(),
        }
    }

    /// The opposite of [`Self::from_player_command`]. Usually returns one command; none if the wire
    /// command is invalid.
    ///
    /// On the wire, the two automatic modes of an engineer change separately, but in the simulation
    /// together, so the other one is looked up in `world`.
    pub fn to_player_commands(
        &self,
        player_id: u8,
        flags: u8,
        world: &World,
    ) -> Vec<PlayerCommand> {
        let shift_queue = (flags & NET_CMD_FLAG_SHIFT_QUEUE) != 0;
        let command = match self.clone() {
            Self::Move { unit_ids, x, z } => PlayerCommand::Move {
                player_id,
                unit_ids,
                x,
                z,
                shift_queue,
            },
            Self::FormationMove {
                unit_ids,
                x,
                z,
                facing_rad,
                spacing,
            } => PlayerCommand::FormationMove {
                player_id,
                unit_ids,
                center_x: x,
                center_z: z,
                facing_rad,
                spacing,
                shift_queue,
            },
            Self::AttackEntity {
                unit_ids,
                target_entity_id,
            } => PlayerCommand::AttackEntity {
                player_id,
                unit_ids,
                target_id: target_entity_id,
                shift_queue,
            },
            Self::Stop { unit_ids } => PlayerCommand::Stop {
                player_id,
                unit_ids,
            },
            Self::Fortify { unit_ids, mode } => PlayerCommand::Fortify {
                player_id,
                unit_ids,
                enable: mode.to_enable(),
                shift_queue,
            },
            Self::Garrison {
                unit_ids,
                building_id,
            } => PlayerCommand::Garrison {
                player_id,
                unit_ids,
                building_id,
                shift_queue,
            },
            Self::Ungarrison { building_id } => PlayerCommand::Ungarrison {
                player_id,
                building_id,
            },
            Self::BuildOrder {
                engineer_id,
                building_kind,
                x,
                z,
            } => {
                let Some(kind) = BuildingKind::from_u8(building_kind) else {
                    return Vec::new();
                };
                PlayerCommand::BuildOrder {
                    player_id,
                    engineer_id,
                    kind,
                    x,
                    z,
                    shift_queue,
                }
            }
            Self::RepairOrAssist {
                engineer_ids,
                building_id,
            } => PlayerCommand::RepairOrAssist {
                player_id,
                engineer_ids,
                building_id,
                shift_queue,
            },
            Self::CollectScrap {
                engineer_ids,
                scrap_id,
                x,
                z,
            } => PlayerCommand::CollectScrap {
                player_id,
                engineer_ids,
                scrap_id,
                x,
                z,
                radius: COLLECT_SCRAP_RADIUS,
                shift_queue,
            },
            Self::ToggleAutoRepair {
                engineer_ids,
                enabled,
            } => {
                let units = &world.units;
                return owned_units(world, player_id, &engineer_ids)
                    .map(|(id, i)| PlayerCommand::EngineerAutoMode {
                        player_id,
                        engineer_ids: vec![id],
                        auto_repair: enabled,
                        auto_reclaim: units.auto_reclaim[i] != 0,
                        reclaim_center_x: units.reclaim_center_x[i],
                        reclaim_center_z: units.reclaim_center_z[i],
                        reclaim_radius: units.reclaim_radius[i],
                    })
                    .collect();
            }
            Self::ToggleAreaCollect {
                engineer_ids,
                enabled,
                center_x,
                center_z,
                radius,
            } => {
                return owned_units(world, player_id, &engineer_ids)
                    .map(|(id, i)| PlayerCommand::EngineerAutoMode {
                        player_id,
                        engineer_ids: vec![id],
                        auto_repair: world.units.auto_repair[i] != 0,
                        auto_reclaim: enabled,
                        reclaim_center_x: center_x,
                        reclaim_center_z: center_z,
                        reclaim_radius: radius,
                    })
                    .collect();
            }
            Self::HelipadReload {
                unit_ids,
                helipad_id,
            } => PlayerCommand::HelipadReload {
                player_id,
                heli_ids: unit_ids,
                helipad_id,
                shift_queue,
            },
            Self::QueueUnit {
                building_id,
                unit_kind,
                count,
            } => {
                let Some(kind) = UnitKind::from_u8(unit_kind) else {
                    return Vec::new();
                };
                let queue_one = PlayerCommand::QueueUnit {
                    player_id,
                    building_id,
                    kind,
                };
                return vec![queue_one; count.clamp(1, 16) as usize];
            }
            Self::CancelQueue {
                building_id,
                slot_index,
            } => PlayerCommand::CancelQueue {
                player_id,
                building_id,
                slot: slot_index as usize,
            },
            Self::CancelBuilding { building_id } => PlayerCommand::CancelQueue {
                player_id,
                building_id,
                slot: usize::MAX,
            },
            Self::SetRally {
                building_id, x, z, ..
            } => PlayerCommand::SetRally {
                player_id,
                building_id,
                x,
                z,
            },
            Self::HoldFire { unit_ids, mode } => PlayerCommand::HoldFire {
                player_id,
                unit_ids,
                enable: mode.to_enable(),
            },
            Self::RepairUnit {
                engineer_ids,
                target_unit_id,
            } => PlayerCommand::RepairUnit {
                player_id,
                engineer_ids,
                unit_id: target_unit_id,
                shift_queue,
            },
            Self::RepairAtBuilding {
                unit_ids,
                building_id,
            } => PlayerCommand::RepairAtBuilding {
                player_id,
                unit_ids,
                building_id,
                shift_queue,
            },
            Self::EjectDocked { building_id } => PlayerCommand::EjectDocked {
                player_id,
                building_id,
            },
            Self::ArtilleryCall { x, z } => PlayerCommand::ArtilleryCall { player_id, x, z },
            Self::SmokeCall { x, z } => PlayerCommand::SmokeCall { player_id, x, z },
            Self::LoadTransport {
                unit_ids,
                target_id,
            } => PlayerCommand::LoadTransport {
                player_id,
                unit_ids,
                target_id,
                shift_queue,
            },
            Self::UnloadTransport {
                unit_ids,
                here,
                x,
                z,
            } => PlayerCommand::UnloadTransport {
                player_id,
                unit_ids,
                here,
                x,
                z,
                shift_queue,
            },
        };
        vec![command]
    }
}

/// The ID and index of each of these units that belongs to the player.
fn owned_units<'a>(
    world: &'a World,
    player_id: u8,
    unit_ids: &'a [u32],
) -> impl Iterator<Item = (u32, usize)> + 'a {
    unit_ids.iter().filter_map(move |&id| {
        let index = world.units.index_of(id)?;
        (world.units.owner[index] == player_id).then_some((id, index))
    })
}
