// Generated from the Rust simulation by crates/rts-sim/tests/client_constants.rs. Do not edit.
// To update: UPDATE_GOLDEN=1 cargo test -p rts-sim --test client_constants

export const UnitKind = {
  Engineer: 0,
  Infantry: 1,
  Tank: 2,
  Helicopter: 3,
};

export const UnitFlags = {
  None: 0,
  Alive: 0x0001,
  Moving: 0x0002,
  Shooting: 0x0004,
  Fortifying: 0x0008,
  Fortified: 0x0010,
  Stealth: 0x0020,
  Revealed: 0x0040,
  Garrisoned: 0x0080,
  Selected: 0x0100,
  LowAmmo: 0x0200,
  Working: 0x0400,
  AutoRepair: 0x0800,
  AutoScrap: 0x1000,
  HoldFire: 0x2000,
  LofBlocked: 0x4000,
  Docked: 0x8000,
  Suppressed: 0x00010000,
  LightCover: 0x00020000,
  BazookaMode: 0x00040000,
};

export const BuildingKind = {
  Barracks: 0,
  Factory: 1,
  Helipad: 2,
  CivilianSmall: 3,
  CivilianLarge: 4,
  OilDerrick: 5,
  CivilianBlock: 6,
  CivilianTower: 7,
  Bridge: 8,
};

export const BuildingFlags = {
  None: 0,
  Alive: 0x0001,
  UnderConstruction: 0x0002,
  Producing: 0x0004,
  ReloadingHeli: 0x0008,
  Ruined: 0x0010,
  Selected: 0x0020,
  Capturing: 0x0040,
  RepairingUnit: 0x0080,
};
