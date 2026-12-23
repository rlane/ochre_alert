//! The map for more than 2 teams: a town on an island, inside a moat with four rivers running
//! outwards between the bases.
//!
//! Two highways cross on the island, and another one connects the bases all around the map.

use super::builder::{BridgeSize, Heading, MapBuilder, RiverKnot};
use super::ForestSpecies::{self, Broadleaf, Mixed, Pine};
use super::{
    uv_to_world, BankStyle, BridgeSpan, BridgeStyle, MapFeatures, MapTier, RoadKind, ISO_SIN_PITCH,
};
use crate::types::BuildingKind::{self, CivilianLarge, CivilianSmall, OilDerrick};

/// `(u, v, radius, density, species)`
type Forest = (f32, f32, f32, f32, ForestSpecies);

const FORESTS_SMALL: &[Forest] = &[
    (-40.0, 16.0, 8.0, 0.78, Mixed),
    (40.0, -16.0, 8.0, 0.78, Mixed),
    (-16.0, -40.0, 8.0, 0.78, Pine),
    (16.0, 40.0, 8.0, 0.78, Pine),
];
const FORESTS_MEDIUM: &[Forest] = &[
    (-54.0, 20.0, 10.5, 0.80, Mixed),
    (54.0, -20.0, 10.5, 0.80, Mixed),
    (-20.0, -54.0, 10.5, 0.80, Pine),
    (20.0, 54.0, 10.5, 0.80, Pine),
    (-54.0, -20.0, 9.5, 0.75, Broadleaf),
    (54.0, 20.0, 9.5, 0.75, Broadleaf),
    (20.0, -54.0, 9.5, 0.75, Mixed),
    (-20.0, 54.0, 9.5, 0.75, Mixed),
];
const FORESTS_LARGE: &[Forest] = &[
    (-66.0, 26.0, 13.0, 0.82, Mixed),
    (66.0, -26.0, 13.0, 0.82, Mixed),
    (-26.0, -66.0, 13.0, 0.82, Pine),
    (26.0, 66.0, 13.0, 0.82, Pine),
    (-74.0, -28.0, 12.0, 0.78, Broadleaf),
    (74.0, 28.0, 12.0, 0.78, Broadleaf),
    (28.0, -74.0, 12.0, 0.78, Mixed),
    (-28.0, 74.0, 12.0, 0.78, Mixed),
    (-106.0, 22.0, 12.0, 0.80, Pine),
    (106.0, -22.0, 12.0, 0.80, Pine),
    (-22.0, -106.0, 12.0, 0.80, Broadleaf),
    (22.0, 106.0, 12.0, 0.80, Broadleaf),
];
const FORESTS_HUGE: &[Forest] = &[
    (-80.0, 32.0, 15.5, 0.84, Mixed),
    (80.0, -32.0, 15.5, 0.84, Mixed),
    (-32.0, -80.0, 15.5, 0.84, Pine),
    (32.0, 80.0, 15.5, 0.84, Pine),
    (-80.0, -32.0, 15.0, 0.80, Broadleaf),
    (80.0, 32.0, 15.0, 0.80, Broadleaf),
    (32.0, -80.0, 15.0, 0.80, Mixed),
    (-32.0, 80.0, 15.0, 0.80, Mixed),
    (-126.0, 28.0, 15.0, 0.82, Pine),
    (126.0, -28.0, 15.0, 0.82, Pine),
    (-28.0, -126.0, 15.0, 0.82, Broadleaf),
    (28.0, 126.0, 15.0, 0.82, Broadleaf),
    (-126.0, -28.0, 14.5, 0.82, Mixed),
    (126.0, 28.0, 14.5, 0.82, Mixed),
    (28.0, -126.0, 14.5, 0.82, Pine),
    (-28.0, 126.0, 14.5, 0.82, Pine),
];

/// Hills with an oil derrick on top: `(u, v, ramp_u, ramp_v)`, with the direction of the ramp.
type Hill = (f32, f32, f32, f32);

const HILLS_SMALL: &[Hill] = &[(-52.0, 24.0, 16.0, -22.0), (52.0, -24.0, -16.0, 22.0)];
const HILLS_MEDIUM: &[Hill] = &[
    (-72.0, 34.0, 18.0, -28.0),
    (72.0, -34.0, -18.0, 28.0),
    (34.0, 72.0, -28.0, -18.0),
    (-34.0, -72.0, 28.0, 18.0),
];
const HILLS_LARGE: &[Hill] = &[
    (-90.0, 42.0, 18.0, -28.0),
    (90.0, -42.0, -18.0, 28.0),
    (42.0, 90.0, -28.0, -18.0),
    (-42.0, -90.0, 28.0, 18.0),
];
const HILLS_HUGE: &[Hill] = &[
    (-108.0, 50.0, 18.0, -28.0),
    (108.0, -50.0, -18.0, 28.0),
    (50.0, 108.0, -28.0, -18.0),
    (-50.0, -108.0, 28.0, 18.0),
    (-108.0, -50.0, 18.0, 28.0),
    (108.0, 50.0, -18.0, -28.0),
    (-50.0, 108.0, 28.0, -18.0),
    (50.0, -108.0, -28.0, 18.0),
];

/// `(u, v, kind)`
type House = (f32, f32, BuildingKind);

const HOUSES_ISLAND: &[House] = &[
    (-8.5, 8.5, CivilianSmall),
    (8.5, 8.5, CivilianSmall),
    (8.5, -8.5, CivilianSmall),
    (-8.5, -8.5, CivilianSmall),
];
const HOUSES_MEDIUM: &[House] = &[
    (-50.0, 12.0, CivilianSmall),
    (50.0, -12.0, CivilianSmall),
    (12.0, 50.0, CivilianSmall),
    (-12.0, -50.0, CivilianSmall),
];
const HOUSES_LARGE: &[House] = &[
    (-16.5, 8.5, CivilianSmall),
    (16.5, 8.5, CivilianSmall),
    (16.5, -8.5, CivilianSmall),
    (-16.5, -8.5, CivilianSmall),
    (-64.0, 12.5, CivilianLarge),
    (-64.0, -12.5, CivilianSmall),
    (64.0, -12.5, CivilianLarge),
    (64.0, 12.5, CivilianSmall),
    (12.5, 64.0, CivilianLarge),
    (-12.5, 64.0, CivilianSmall),
    (-12.5, -64.0, CivilianLarge),
    (12.5, -64.0, CivilianSmall),
];
const HOUSES_HUGE: &[House] = &[
    (-17.5, 8.5, CivilianSmall),
    (17.5, 8.5, CivilianSmall),
    (17.5, -8.5, CivilianSmall),
    (-17.5, -8.5, CivilianSmall),
    (-8.5, 17.5, CivilianSmall),
    (8.5, 17.5, CivilianSmall),
    (8.5, -17.5, CivilianSmall),
    (-8.5, -17.5, CivilianSmall),
    (-76.0, 12.5, CivilianLarge),
    (-88.0, 12.5, CivilianSmall),
    (-76.0, -12.5, CivilianSmall),
    (-88.0, -12.5, CivilianSmall),
    (76.0, -12.5, CivilianLarge),
    (88.0, -12.5, CivilianSmall),
    (76.0, 12.5, CivilianSmall),
    (88.0, 12.5, CivilianSmall),
    (12.5, 76.0, CivilianLarge),
    (12.5, 88.0, CivilianSmall),
    (-12.5, 76.0, CivilianSmall),
    (-12.5, 88.0, CivilianSmall),
    (-12.5, -76.0, CivilianLarge),
    (-12.5, -88.0, CivilianSmall),
    (12.5, -76.0, CivilianSmall),
    (12.5, -88.0, CivilianSmall),
];

pub(super) fn build(mut map: MapBuilder) -> (MapFeatures, Vec<(BuildingKind, f32, f32)>) {
    let base_u = 112.0 * map.scale;
    let moat_r = map.tier.pick([25.0, 25.0, 32.0, 38.0]);

    add_rivers(&mut map, moat_r);
    for (at, heading) in [
        ((-moat_r, 0.0), Heading::Horizontal),
        ((moat_r, 0.0), Heading::Horizontal),
        ((0.0, moat_r), Heading::Vertical),
        ((0.0, -moat_r), Heading::Vertical),
    ] {
        let size = BridgeSize {
            length: 18.0,
            width: 12.3,
            ramp_len: 3.2,
        };
        map.bridge(at, heading, size, BridgeStyle::StoneArch);
    }
    add_plazas(&mut map);
    add_cross_highways(&mut map, base_u);
    add_ring_highway(&mut map, base_u);

    let forests = map
        .tier
        .pick([FORESTS_SMALL, FORESTS_MEDIUM, FORESTS_LARGE, FORESTS_HUGE]);
    for &(u, v, radius, density, species) in forests {
        map.forest(map.at(u, v), radius, density, species);
    }

    add_hills_and_derricks(&mut map);
    map.houses(HOUSES_ISLAND);
    map.houses(
        map.tier
            .pick([&[], HOUSES_MEDIUM, HOUSES_LARGE, HOUSES_HUGE]),
    );
    map.finish()
}

fn add_rivers(map: &mut MapBuilder, moat_r: f32) {
    use BankStyle::{NaturalBank, UrbanSeawall};
    map.moat(moat_r, 4.3);
    let s = map.scale;
    let start = moat_r * std::f32::consts::FRAC_1_SQRT_2;
    let near = (36.0 * s).max(start + 10.0);
    let river: [RiverKnot; 5] = [
        (start, start, 4.4, UrbanSeawall),
        (near, near, 4.5, NaturalBank),
        (64.0 * s, 68.0 * s, 4.6, NaturalBank),
        (96.0 * s, 96.0 * s, 4.8, NaturalBank),
        (136.0 * s, 136.0 * s, 5.0, NaturalBank),
    ];
    for (sign_u, sign_v) in [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        map.river(
            &river.map(|(u, v, half_width, bank)| (u * sign_u, v * sign_v, half_width, bank)),
        );
    }
}

/// The island's plaza stays inside the moat; the others are in the towns along the highways.
fn add_plazas(map: &mut MapBuilder) {
    let (half_x, half_z) = map
        .tier
        .pick([(13.5, 13.5), (13.5, 13.5), (21.0, 13.5), (22.0, 22.0)]);
    map.plaza(0.0, 0.0, half_x, half_z);

    let (town_u, along, across) = match map.tier {
        MapTier::Small => return,
        MapTier::Medium => {
            // Beside the highways, not across them.
            map.plaza(-50.0, 8.25, 4.5, 8.25);
            map.plaza(50.0, -8.25, 4.5, 8.25);
            map.plaza(8.25, 50.0, 8.25, 4.5);
            map.plaza(-8.25, -50.0, 8.25, 4.5);
            return;
        }
        MapTier::Large => (64.0, 6.5, 18.0),
        MapTier::Huge => (82.0, 11.5, 18.0),
    };
    map.plaza(-town_u, 0.0, along, across);
    map.plaza(town_u, 0.0, along, across);
    map.plaza(0.0, town_u, across, along);
    map.plaza(0.0, -town_u, across, along);
}

fn add_cross_highways(map: &mut MapBuilder, base_u: f32) {
    let points = [-base_u, 0.0, base_u];
    map.road(
        RoadKind::Highway,
        7.5,
        points.map(|u| map.at(u, 0.0)).to_vec(),
    );
    map.crosswalks(Heading::Horizontal, 7.2, &[(-9.0, 0.0), (9.0, 0.0)]);
    map.road(
        RoadKind::Highway,
        7.5,
        points.map(|v| map.at(0.0, v)).to_vec(),
    );
    map.crosswalks(Heading::Vertical, 7.2, &[(0.0, 9.0), (0.0, -9.0)]);
}

/// An octagon through all bases. It crosses each river on a bridge at ±45° on the screen.
fn add_ring_highway(map: &mut MapBuilder, base_u: f32) {
    let diagonal_slope = 1.0 / ISO_SIN_PITCH;
    let bridge_u = 68.5 * map.scale;
    let bridge_v = (base_u - bridge_u) * diagonal_slope;
    let mut bridge = |u: f32, v: f32, heading: Heading| -> BridgeSpan {
        let size = BridgeSize {
            length: 20.0,
            width: 11.7,
            ramp_len: 3.2,
        };
        map.bridge((u, v), heading, size, BridgeStyle::ConcreteGirder)
    };
    let upper_left = bridge(-bridge_u, bridge_v, Heading::Rising);
    let upper_right = bridge(bridge_u, bridge_v, Heading::Falling);
    let lower_right = bridge(bridge_u, -bridge_v, Heading::Rising);
    let lower_left = bridge(-bridge_u, -bridge_v, Heading::Falling);

    let corner_u = base_u - base_u / diagonal_slope;
    let points = vec![
        map.at(-base_u, 0.0),
        [upper_left.x0, upper_left.z0],
        [upper_left.x1, upper_left.z1],
        map.at(-corner_u, base_u),
        map.at(0.0, base_u),
        map.at(corner_u, base_u),
        [upper_right.x0, upper_right.z0],
        [upper_right.x1, upper_right.z1],
        map.at(base_u, 0.0),
        [lower_right.x1, lower_right.z1],
        [lower_right.x0, lower_right.z0],
        map.at(corner_u, -base_u),
        map.at(0.0, -base_u),
        map.at(-corner_u, -base_u),
        [lower_left.x1, lower_left.z1],
        [lower_left.x0, lower_left.z0],
        map.at(-base_u, 0.0),
    ];
    map.road(RoadKind::Highway, 6.9, points);
}

fn add_hills_and_derricks(map: &mut MapBuilder) {
    let size = map.scale.clamp(0.84, 1.15);
    let hills = map
        .tier
        .pick([HILLS_SMALL, HILLS_MEDIUM, HILLS_LARGE, HILLS_HUGE]);
    for &(u, v, ramp_u, ramp_v) in hills {
        let at = map.at(u, v);
        let [ramp_x, ramp_z] = uv_to_world(0.0, 0.0, ramp_u, ramp_v);
        let ramp_angle = ramp_z.atan2(ramp_x);
        map.cliff(at, (11.5 * size, 9.8 * size), 3.0, Some(ramp_angle));
        map.building(OilDerrick, at);
    }
    if map.tier == MapTier::Large {
        map.building(OilDerrick, map.at(-54.0, -24.0));
        map.building(OilDerrick, map.at(54.0, 24.0));
    }
}
