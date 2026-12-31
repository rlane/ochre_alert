//! The map of the playtest scenarios and of tests that need a certain piece of ground. Nobody can
//! select it for a match. Unlike the real maps it is written by hand and never changes with the
//! map generator, so the scenarios can use fixed coordinates.
//!
//! A river runs from corner to corner along `x = z`, with a bridge in the middle and one on either
//! side. Each bank has a hamlet, some woods, an Oil Derrick on a hilltop and one on level ground.
//! The second half is the first one turned by 180°.

use std::sync::Arc;

use crate::map_features::RoadKind;
use crate::map_layout::{
    BridgeEntry, BuildingEntry, CliffEntry, CropRuns, FordEntry, MapLayout, Reachability, RoadEntry,
};
use crate::types::{BuildingKind, MapId, MatchConfig, DEFAULT_MAP_WIDTH};

const SIZE: u32 = DEFAULT_MAP_WIDTH;
const SIDE: f32 = SIZE as f32;
const RIVER_HALF_WIDTH: f32 = 6.0;

/// `(position on the river, width)`
const BRIDGES: [(f32, f32); 3] = [(128.0, 14.0), (73.0, 11.7), (183.0, 11.7)];
/// Half the length of a bridge along `x` and along `z`.
const BRIDGE_REACH: f32 = 7.0;

/// `(x, z, radius)` of the woods on the south-west bank.
const WOODS: [(f32, f32, f32); 5] = [
    (82.0, 137.0, 5.5),
    (150.0, 190.0, 7.0),
    (26.0, 150.0, 9.0),
    (40.0, 90.0, 8.0),
    (160.0, 226.0, 10.0),
];

/// Buildings on the south-west bank.
const BUILDINGS: [(BuildingKind, f32, f32); 7] = [
    (BuildingKind::CivilianSmall, 68.0, 131.0),
    (BuildingKind::CivilianLarge, 56.0, 126.0),
    (BuildingKind::CivilianSmall, 57.0, 138.0),
    (BuildingKind::CivilianSmall, 66.0, 146.0),
    (BuildingKind::CivilianSmall, 48.0, 134.0),
    (BuildingKind::OilDerrick, HILLTOP.0, HILLTOP.1),
    (BuildingKind::OilDerrick, 24.0, 116.0),
];
const HILLTOP: (f32, f32) = (114.0, 186.0);

pub fn layout() -> MapLayout {
    let turned = |x: f32, z: f32| [SIDE - x, SIDE - z];
    let bases = vec![[45.0, 211.0], turned(45.0, 211.0)];
    let bridges = BRIDGES.map(|(at, width)| BridgeEntry {
        a: [at - BRIDGE_REACH, at + BRIDGE_REACH],
        b: [at + BRIDGE_REACH, at - BRIDGE_REACH],
        width,
        ramp_len: 3.2,
        infantry_only: false,
        destructible: false,
    });
    let track = |width: f32, points: Vec<[f32; 2]>| RoadEntry {
        kind: RoadKind::DirtTrack,
        width,
        points,
    };
    let roads = vec![
        track(6.8, vec![bases[0], [128.0, 128.0], bases[1]]),
        track(
            5.6,
            vec![
                bases[0],
                [42.0, 104.0],
                [73.0, 73.0],
                [104.0, 42.0],
                bases[1],
            ],
        ),
        track(
            5.6,
            vec![
                bases[0],
                [152.0, 214.0],
                [183.0, 183.0],
                [214.0, 152.0],
                bases[1],
            ],
        ),
    ];
    let hill = |[x, z]: [f32; 2], ramp_angle_rad: f32| CliffEntry {
        c: [x, z],
        rx: 19.0,
        rz: 19.0,
        angle_rad: 0.0,
        top_height: 3.8,
        ramp_angle_rad: Some(ramp_angle_rad),
        extra_ramps: Vec::new(),
        polygon: Vec::new(),
        ramp_portals: Vec::new(),
        allow_spawn: false,
        flat_top: false,
    };
    let (hill_x, hill_z) = HILLTOP;
    MapLayout {
        generator_version: 0,
        map: MapId::Farmland,
        seed: 0,
        attempt: 0,
        teams: 2,
        size: SIZE,
        bases,
        hill_phase: 0.7,
        rivers: vec![vec![
            [-10.0, -10.0, RIVER_HALF_WIDTH],
            [SIDE * 0.5, SIDE * 0.5, RIVER_HALF_WIDTH],
            [SIDE + 10.0, SIDE + 10.0, RIVER_HALF_WIDTH],
        ]],
        ocean_base: false,
        water_bodies: Vec::new(),
        bridges: bridges.into(),
        roads,
        buildings: BUILDINGS
            .into_iter()
            .chain(BUILDINGS.map(|(kind, x, z)| (kind, SIDE - x, SIDE - z)))
            .map(|(kind, x, z)| BuildingEntry::new(kind, x, z))
            .collect(),
        forest_runs: forest_runs(),
        crop_runs: CropRuns::default(),
        fields: Vec::new(),
        village: None,
        cliffs: vec![
            hill([hill_x, hill_z], std::f32::consts::PI),
            hill(turned(hill_x, hill_z), 0.0),
        ],
        squares: Vec::new(),
        fords: Vec::new(),
        building_reach: Vec::new(),
    }
}

/// `[z, x_start, length]` rows of every wood.
fn forest_runs() -> Vec<[u32; 3]> {
    let turned = WOODS.map(|(x, z, r)| (SIDE - x, SIDE - z, r));
    let mut runs = Vec::new();
    for (x, z, radius) in WOODS.into_iter().chain(turned) {
        for row in (z - radius).ceil() as u32..(z + radius).floor() as u32 {
            let across = (radius * radius - (row as f32 + 0.5 - z).powi(2))
                .max(0.0)
                .sqrt();
            let (from, to) = ((x - across).round() as u32, (x + across).round() as u32);
            if to > from {
                runs.push([row, from, to - from]);
            }
        }
    }
    runs
}

impl MatchConfig {
    /// A match of two teams on the proving ground.
    pub fn on_proving_ground(players: u8) -> Self {
        let mut config = Self::symmetric(0, players, 2);
        config.map = MapId::Farmland;
        config.layout = Some(Arc::new(layout()));
        config
    }

    /// A match of two teams on the showcase terrain-mechanics test map.
    pub fn on_terrain_mechanics(players: u8) -> Self {
        let mut config = Self::symmetric(0, players, 2);
        config.map = MapId::Farmland;
        config.layout = Some(Arc::new(terrain_mechanics_layout()));
        config
    }
}

/// 180°-symmetric showcase map exercising every terrain mechanic:
/// - Elevated polygonal 2-ramp spawn plateaus (`allow_spawn: true`).
/// - 2-ramp oval overlook hills (`Reachability::Tank` Oil Derricks) & 0-ramp crag ridges.
/// - Destructible vehicle bridges, destructible infantry-only footbridge, and shallow fords.
/// - Forest-locked `Reachability::Infantry` Oil Derricks and moat-island `Reachability::Air` Oil Derricks.
pub fn terrain_mechanics_layout() -> MapLayout {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

    let turned = |x: f32, z: f32| [SIDE - x, SIDE - z];
    let bases = vec![[44.0, 212.0], turned(44.0, 212.0)];

    // Polygonal spawn plateaus (chamfered 60×60 octagons) with 2 wide ramp portals each.
    let sw_poly: Vec<[f32; 2]> = vec![
        [22.0, 182.0],
        [66.0, 182.0],
        [74.0, 190.0],
        [74.0, 234.0],
        [66.0, 242.0],
        [22.0, 242.0],
        [14.0, 234.0],
        [14.0, 190.0],
    ];
    let ne_poly: Vec<[f32; 2]> = sw_poly.iter().map(|&[x, z]| turned(x, z)).collect();
    let sw_portals = vec![[44.0, 182.0, 10.0], [74.0, 212.0, 10.0]];
    let ne_portals: Vec<[f32; 3]> = sw_portals
        .iter()
        .map(|&[x, z, hw]| {
            let [tx, tz] = turned(x, z);
            [tx, tz, hw]
        })
        .collect();

    let circular_moat = |cx: f32, cz: f32, radius: f32, half_width: f32| -> Vec<[f32; 3]> {
        let steps = 32;
        (0..=steps)
            .map(|i| {
                let a = (i as f32 / steps as f32) * TAU;
                [
                    cx + libm::cosf(a) * radius,
                    cz + libm::sinf(a) * radius,
                    half_width,
                ]
            })
            .collect()
    };

    let forest_annulus = |cx: f32, cz: f32, inner_r: f32, outer_r: f32| -> Vec<[u32; 3]> {
        let mut runs = Vec::new();
        for z in 0..SIZE {
            let mut x = 0;
            while x < SIZE {
                let inside = |px: u32| {
                    let d = (px as f32 + 0.5 - cx).hypot(z as f32 + 0.5 - cz);
                    d >= inner_r && d <= outer_r
                };
                if inside(x) {
                    let start = x;
                    while x < SIZE && inside(x) {
                        x += 1;
                    }
                    runs.push([z, start, x - start]);
                } else {
                    x += 1;
                }
            }
        }
        runs
    };

    let mut forest_runs = Vec::new();
    forest_runs.extend(forest_annulus(144.0, 224.0, 8.5, 15.5));
    forest_runs.extend(forest_annulus(112.0, 32.0, 8.5, 15.5));

    let bridge = |at: f32, width: f32, infantry_only: bool, destructible: bool| BridgeEntry {
        a: [at - 8.5, at + 8.5],
        b: [at + 8.5, at - 8.5],
        width,
        ramp_len: 3.2,
        infantry_only,
        destructible,
    };
    let ford = |at: f32, width: f32| FordEntry {
        a: [at - 9.0, at + 9.0],
        b: [at + 9.0, at - 9.0],
        width,
    };

    let road_a = vec![
        bases[0],
        [44.0, 182.0],
        [72.0, 162.0],
        [80.0, 116.0],
        [98.0, 98.0],
        [124.0, 52.0],
        [182.0, 44.0],
        bases[1],
    ];
    let road_b: Vec<[f32; 2]> = road_a.iter().map(|&[x, z]| turned(x, z)).collect();

    let buildings = vec![
        BuildingEntry::new(BuildingKind::OilDerrick, 106.0, 174.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 150.0, 82.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 144.0, 224.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 112.0, 32.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 38.0, 120.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 218.0, 136.0),
    ];

    MapLayout {
        generator_version: 0,
        map: MapId::Farmland,
        seed: 0,
        attempt: 0,
        teams: 2,
        size: SIZE,
        bases,
        hill_phase: 0.7,
        rivers: vec![
            vec![
                [-10.0, -10.0, 7.0],
                [SIDE * 0.5, SIDE * 0.5, 7.0],
                [SIDE + 10.0, SIDE + 10.0, 7.0],
            ],
            circular_moat(38.0, 120.0, 22.0, 5.5),
            circular_moat(218.0, 136.0, 22.0, 5.5),
        ],
        ocean_base: false,
        water_bodies: Vec::new(),
        bridges: vec![
            bridge(98.0, 12.0, false, true),
            bridge(128.0, 4.6, true, true),
            bridge(158.0, 12.0, false, true),
        ],
        roads: vec![
            RoadEntry {
                kind: RoadKind::DirtTrack,
                width: 6.0,
                points: road_a,
            },
            RoadEntry {
                kind: RoadKind::DirtTrack,
                width: 6.0,
                points: road_b,
            },
        ],
        buildings,
        forest_runs,
        crop_runs: CropRuns::default(),
        fields: Vec::new(),
        village: None,
        cliffs: vec![
            // Spawn plateaus (polygonal, 2 ramp portals, allow_spawn).
            CliffEntry {
                c: [44.0, 212.0],
                rx: 30.0,
                rz: 30.0,
                angle_rad: 0.0,
                top_height: 3.4,
                ramp_angle_rad: None,
                extra_ramps: Vec::new(),
                polygon: sw_poly,
                ramp_portals: sw_portals,
                allow_spawn: true,
                flat_top: false,
            },
            CliffEntry {
                c: turned(44.0, 212.0),
                rx: 30.0,
                rz: 30.0,
                angle_rad: 0.0,
                top_height: 3.4,
                ramp_angle_rad: None,
                extra_ramps: Vec::new(),
                polygon: ne_poly,
                ramp_portals: ne_portals,
                allow_spawn: true,
                flat_top: false,
            },
            // 2-ramp oval overlook hills holding Tank-reachable Oil Derricks.
            CliffEntry {
                c: [106.0, 174.0],
                rx: 18.0,
                rz: 15.0,
                angle_rad: 0.0,
                top_height: 3.4,
                ramp_angle_rad: Some(PI),
                extra_ramps: vec![-FRAC_PI_2],
                polygon: Vec::new(),
                ramp_portals: Vec::new(),
                allow_spawn: false,
                flat_top: false,
            },
            CliffEntry {
                c: turned(106.0, 174.0),
                rx: 18.0,
                rz: 15.0,
                angle_rad: 0.0,
                top_height: 3.4,
                ramp_angle_rad: Some(0.0),
                extra_ramps: vec![FRAC_PI_2],
                polygon: Vec::new(),
                ramp_portals: Vec::new(),
                allow_spawn: false,
                flat_top: false,
            },
            // 0-ramp impassable crag ridges.
            CliffEntry {
                c: [94.0, 226.0],
                rx: 12.0,
                rz: 7.0,
                angle_rad: FRAC_PI_4,
                top_height: 4.4,
                ramp_angle_rad: None,
                extra_ramps: Vec::new(),
                polygon: Vec::new(),
                ramp_portals: Vec::new(),
                allow_spawn: false,
                flat_top: false,
            },
            CliffEntry {
                c: turned(94.0, 226.0),
                rx: 12.0,
                rz: 7.0,
                angle_rad: FRAC_PI_4,
                top_height: 4.4,
                ramp_angle_rad: None,
                extra_ramps: Vec::new(),
                polygon: Vec::new(),
                ramp_portals: Vec::new(),
                allow_spawn: false,
                flat_top: false,
            },
        ],
        squares: Vec::new(),
        fords: vec![ford(72.0, 7.0), ford(184.0, 7.0)],
        building_reach: vec![
            (2, Reachability::Infantry),
            (3, Reachability::Infantry),
            (4, Reachability::Air),
            (5, Reachability::Air),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{map_layout, terrain::MapMetadata, World};

    #[test]
    fn layout_is_valid_and_its_buildings_stand_on_legal_ground() {
        assert_eq!(MapLayout::decode(&layout().encode()).unwrap(), layout());
        let (mut grid, meta, _): (_, MapMetadata, _) = map_layout::build(&layout());
        for (id, b) in (1..).zip(&meta.civilian_buildings) {
            assert!(
                grid.can_place_building(b.kind, b.x, b.z),
                "{:?} at ({}, {})",
                b.kind,
                b.x,
                b.z
            );
            let (fx, fz) = b.kind.footprint();
            grid.set_building_footprint(id, b.x, b.z, fx, fz, true);
        }
        let world = World::new_match(MatchConfig::on_proving_ground(4));
        assert_eq!((world.team_count, world.map_features.bridges.len()), (2, 3));
    }

    #[test]
    fn terrain_mechanics_layout_passes_map_check_and_roundtrips() {
        let m = terrain_mechanics_layout();
        assert_eq!(MapLayout::decode(&m.encode()).unwrap(), m);
        crate::map_check::check(&m)
            .unwrap_or_else(|e| panic!("terrain_mechanics_layout failed map_check: {e}"));
    }
}
