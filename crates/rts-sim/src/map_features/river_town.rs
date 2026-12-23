//! The map for 2 teams: a river winds between the bases, through a town in the middle.
//!
//! Three bridges cross it: one in the town, and one on each flank. Apart from the seed's small
//! change to the river, the map is point symmetric.

use super::builder::{BridgeSize, Heading, MapBuilder};
use super::ForestSpecies::{self, Broadleaf, Mixed, Pine};
use super::{
    world_to_uv, BankStyle, BridgeSpan, BridgeStyle, MapFeatures, MapTier, RoadKind, ISO_SIN_PITCH,
};
use crate::types::BuildingKind::{self, CivilianLarge, CivilianSmall, OilDerrick};

/// `(x, z, radius, density, species)` in world coordinates.
type Forest = (f32, f32, f32, f32, ForestSpecies);

const FORESTS_SMALL: &[Forest] = &[
    (62.0, 100.0, 9.0, 0.80, Mixed),
    (130.0, 92.0, 9.0, 0.80, Mixed),
    (92.0, 130.0, 8.5, 0.78, Pine),
    (100.0, 62.0, 8.5, 0.78, Pine),
    (48.0, 128.0, 8.0, 0.75, Broadleaf),
    (144.0, 64.0, 8.0, 0.75, Broadleaf),
];
const FORESTS_MEDIUM: &[Forest] = &[
    (82.0, 134.0, 13.0, 0.85, Mixed),
    (174.0, 122.0, 13.0, 0.85, Mixed),
    (122.0, 174.0, 12.5, 0.80, Pine),
    (134.0, 82.0, 12.5, 0.80, Pine),
    (66.0, 176.0, 10.5, 0.75, Broadleaf),
    (190.0, 80.0, 10.5, 0.75, Broadleaf),
    (94.0, 98.0, 9.5, 0.78, Mixed),
    (162.0, 158.0, 9.5, 0.78, Mixed),
    (54.0, 62.0, 10.0, 0.82, Pine),
    (202.0, 194.0, 10.0, 0.82, Pine),
];
const FORESTS_LARGE: &[Forest] = &[
    (102.0, 168.0, 15.0, 0.86, Mixed),
    (218.0, 152.0, 15.0, 0.86, Mixed),
    (152.0, 218.0, 14.5, 0.82, Pine),
    (168.0, 102.0, 14.5, 0.82, Pine),
    (82.0, 222.0, 13.0, 0.78, Broadleaf),
    (238.0, 98.0, 13.0, 0.78, Broadleaf),
    (118.0, 122.0, 12.5, 0.80, Mixed),
    (202.0, 198.0, 12.5, 0.80, Mixed),
    (66.0, 76.0, 13.5, 0.84, Pine),
    (254.0, 244.0, 13.5, 0.84, Pine),
    (52.0, 144.0, 12.5, 0.82, Broadleaf),
    (268.0, 176.0, 12.5, 0.82, Broadleaf),
    (128.0, 268.0, 13.0, 0.80, Pine),
    (192.0, 52.0, 13.0, 0.80, Pine),
];
const FORESTS_HUGE: &[Forest] = &[
    (122.0, 202.0, 17.5, 0.88, Mixed),
    (262.0, 182.0, 17.5, 0.88, Mixed),
    (182.0, 262.0, 17.0, 0.84, Pine),
    (202.0, 122.0, 17.0, 0.84, Pine),
    (96.0, 266.0, 15.5, 0.80, Broadleaf),
    (288.0, 118.0, 15.5, 0.80, Broadleaf),
    (142.0, 148.0, 15.0, 0.82, Mixed),
    (242.0, 236.0, 15.0, 0.82, Mixed),
    (78.0, 88.0, 16.5, 0.85, Pine),
    (306.0, 296.0, 16.5, 0.85, Pine),
    (62.0, 176.0, 15.5, 0.83, Broadleaf),
    (322.0, 208.0, 15.5, 0.83, Broadleaf),
    (152.0, 326.0, 16.0, 0.82, Pine),
    (232.0, 58.0, 16.0, 0.82, Pine),
    (238.0, 318.0, 16.5, 0.84, Mixed),
    (146.0, 66.0, 16.5, 0.84, Mixed),
    (44.0, 118.0, 14.5, 0.80, Pine),
    (340.0, 266.0, 14.5, 0.80, Pine),
    (118.0, 344.0, 14.5, 0.80, Broadleaf),
    (266.0, 40.0, 14.5, 0.80, Broadleaf),
];

/// The measures that several parts of the map share. Lengths along `u` and `v` are absolute.
struct Layout {
    /// Distance of the bases from the center.
    base_u: f32,
    /// Distance of the flank bridges from the center.
    flank_v: f32,
    /// Distance of the town's avenues from the center, and how far they reach up and down.
    avenue_u: f32,
    avenue_half_v: f32,
    /// Where the upper highway runs horizontally, before and after its bridge.
    upper_in_v: f32,
    upper_out_v: f32,
}

pub(super) fn build(
    mut map: MapBuilder,
    seed: u64,
) -> (MapFeatures, Vec<(BuildingKind, f32, f32)>) {
    let flank_v = 76.0 * map.scale;
    let layout = Layout {
        base_u: 116.0 * map.scale,
        flank_v,
        avenue_u: map.tier.pick([22.0, 24.0, 24.0, 24.0]),
        avenue_half_v: map.tier.pick([18.0, 22.0, 30.0, 38.0]),
        upper_in_v: flank_v - 21.0,
        upper_out_v: flank_v + 21.0,
    };

    add_river(&mut map, &layout, seed);

    let flank_size = BridgeSize {
        length: 22.0,
        width: 11.7,
        ramp_len: 3.5,
    };
    map.bridge(
        (0.0, 0.0),
        Heading::Horizontal,
        BridgeSize {
            length: 19.0,
            width: 14.1,
            ramp_len: 3.5,
        },
        BridgeStyle::StoneArch,
    );
    let upper_bridge = map.bridge(
        (0.0, flank_v),
        Heading::Vertical,
        flank_size,
        BridgeStyle::ConcreteGirder,
    );
    let lower_bridge = map.bridge(
        (0.0, -flank_v),
        Heading::Rising,
        flank_size,
        BridgeStyle::StoneArch,
    );

    add_town_streets(&mut map, &layout);
    add_upper_highway(&mut map, &layout, &upper_bridge);
    let lower_exit = add_lower_highway(&mut map, &layout, &lower_bridge);
    add_dirt_tracks(&mut map, &layout, lower_exit);
    add_plazas(&mut map, &layout, lower_exit);

    let forests = map
        .tier
        .pick([FORESTS_SMALL, FORESTS_MEDIUM, FORESTS_LARGE, FORESTS_HUGE]);
    for &(x, z, radius, density, species) in forests {
        map.forest([x, z], radius, density, species);
    }

    add_cliffs_and_derricks(&mut map);
    add_houses(&mut map, &layout, lower_exit);
    map.finish()
}

fn add_river(map: &mut MapBuilder, layout: &Layout, seed: u64) {
    use BankStyle::{NaturalBank, UrbanSeawall};
    let s = map.scale;
    let jitter = (((seed % 17) as f32) - 8.0) * 0.35 * s;
    let small = map.tier == MapTier::Small;
    let seawall_v = if small { 13.0 } else { 15.0 * s };
    let bend_u = if small { 15.0 } else { 22.0 * s };
    let bend_v = if small { 43.0 } else { 60.0 * s };
    map.river(&[
        (-6.0 * s, 178.0 * s, 5.4, NaturalBank),
        (-26.0 * s + jitter, 128.0 * s, 5.2, NaturalBank),
        (-16.0 * s, 90.0 * s, 4.9, NaturalBank),
        (0.0, layout.flank_v, 4.8, NaturalBank),
        (bend_u, bend_v, 5.0, NaturalBank),
        (16.0 * s, 32.0 * s, 4.9, NaturalBank),
        (0.0, seawall_v, 4.7, UrbanSeawall),
        (0.0, 0.0, 4.7, UrbanSeawall),
        (0.0, -seawall_v, 4.7, UrbanSeawall),
        (-16.0 * s, -32.0 * s, 4.9, NaturalBank),
        (-bend_u, -bend_v, 5.0, NaturalBank),
        (0.0, -layout.flank_v, 4.8, NaturalBank),
        (16.0 * s, -90.0 * s, 4.9, NaturalBank),
        (26.0 * s - jitter, -128.0 * s, 5.2, NaturalBank),
        (6.0 * s, -178.0 * s, 5.4, NaturalBank),
    ]);
}

/// The main road from base to base, and the avenues that cross it.
fn add_town_streets(map: &mut MapBuilder, layout: &Layout) {
    let Layout {
        base_u,
        avenue_u,
        avenue_half_v,
        ..
    } = *layout;
    let main_road = [-base_u, -avenue_u, 0.0, avenue_u, base_u].map(|u| map.at(u, 0.0));
    map.road(RoadKind::Highway, 8.1, main_road.to_vec());
    map.crosswalks(
        Heading::Horizontal,
        7.8,
        &[
            (-16.5, 0.0),
            (-avenue_u - 7.5, 0.0),
            (16.5, 0.0),
            (avenue_u + 7.5, 0.0),
        ],
    );

    for u in [-avenue_u, avenue_u] {
        let avenue = [-avenue_half_v, 0.0, avenue_half_v].map(|v| map.at(u, v));
        map.road(RoadKind::UrbanStreet, 6.6, avenue.to_vec());
        map.crosswalks(Heading::Vertical, 6.3, &[(u, -7.5), (u, 7.5)]);
    }
    if map.tier == MapTier::Huge {
        for u in [-44.0, 44.0] {
            let avenue = [-26.0, 0.0, 26.0].map(|v| map.at(u, v));
            map.road(RoadKind::UrbanStreet, 6.0, avenue.to_vec());
        }
    }
}

/// How much `v` changes along a road at ±45° on the screen, per unit of `u`.
const DIAGONAL_SLOPE: f32 = 1.0 / ISO_SIN_PITCH;

/// Only turns by 45° or 90° on the screen, and crosses the bridge in a straight line.
fn add_upper_highway(map: &mut MapBuilder, layout: &Layout, bridge: &BridgeSpan) {
    let Layout {
        base_u,
        upper_in_v,
        upper_out_v,
        ..
    } = *layout;
    let points = vec![
        map.at(-base_u, 0.0),
        map.at(-base_u + upper_in_v / DIAGONAL_SLOPE, upper_in_v),
        map.at(0.0, upper_in_v),
        [bridge.x0, bridge.z0],
        [bridge.x1, bridge.z1],
        map.at(0.0, upper_out_v),
        map.at(base_u - upper_out_v / DIAGONAL_SLOPE, upper_out_v),
        map.at(base_u, 0.0),
    ];
    map.road(RoadKind::Highway, 7.2, points);
}

/// Returns `(u, v)` of the first bend after the bridge.
fn add_lower_highway(map: &mut MapBuilder, layout: &Layout, bridge: &BridgeSpan) -> (f32, f32) {
    let base_u = layout.base_u;
    // The road runs straight for this long before and after the bridge.
    let lead_len = 8.5_f32;
    let [dx, dz] = Heading::Rising.direction();
    let entry = [bridge.x0 - dx * lead_len, bridge.z0 - dz * lead_len];
    let exit = [bridge.x1 + dx * lead_len, bridge.z1 + dz * lead_len];
    let [entry_u, entry_v] = world_to_uv(map.cx, map.cz, entry[0], entry[1]);
    let [exit_u, exit_v] = world_to_uv(map.cx, map.cz, exit[0], exit[1]);
    let west_u = (-base_u + (-entry_v) / DIAGONAL_SLOPE).min(entry_u - 8.0);
    let east_u = (base_u - (-exit_v) / DIAGONAL_SLOPE).max(exit_u + 8.0);
    let points = vec![
        map.at(-base_u, 0.0),
        map.at(west_u, entry_v),
        entry,
        [bridge.x0, bridge.z0],
        [bridge.x1, bridge.z1],
        exit,
        map.at(east_u, exit_v),
        map.at(base_u, 0.0),
    ];
    map.road(RoadKind::Highway, 7.2, points);
    (exit_u, exit_v)
}

/// Connects the town's avenues with the flank highways.
fn add_dirt_tracks(map: &mut MapBuilder, layout: &Layout, (_, lower_v): (f32, f32)) {
    let Layout {
        avenue_u,
        avenue_half_v,
        upper_in_v,
        ..
    } = *layout;
    let track_u = avenue_u + 18.0 * map.scale;
    let upper = vec![
        map.at(-avenue_u, avenue_half_v),
        map.at(-track_u, (avenue_half_v + upper_in_v) * 0.5),
        map.at(-track_u, upper_in_v),
    ];
    map.road(RoadKind::DirtTrack, 5.1, upper);
    let lower = vec![
        map.at(avenue_u, -avenue_half_v),
        map.at(track_u, (-avenue_half_v + lower_v) * 0.5),
        map.at(track_u, lower_v),
    ];
    map.road(RoadKind::DirtTrack, 5.1, lower);
}

fn add_plazas(map: &mut MapBuilder, layout: &Layout, (lower_u, lower_v): (f32, f32)) {
    let upper_v = layout.upper_in_v;
    // The town's plazas start where the ramps of its bridge end.
    let inner_u = 13.0_f32;
    let outer_u = map.tier.pick([36.5_f32, 38.5, 38.5, 58.5]);
    let half_z = map.tier.pick([15.2, 16.0, 25.2, 25.5]);
    let u = 0.5 * (inner_u + outer_u);
    let half_x = 0.5 * (outer_u - inner_u);
    map.plaza(-u, 0.0, half_x, half_z);
    map.plaza(u, 0.0, half_x, half_z);

    match map.tier {
        MapTier::Small => {
            // Beside the flank highways, not across them.
            map.plaza(-18.0, upper_v - 7.5, 4.5, 7.5);
            map.plaza(lower_u + 16.0, lower_v + 7.5, 4.5, 7.5);
        }
        MapTier::Medium => {
            map.plaza(-17.5, upper_v, 8.0, 15.0);
            map.plaza(lower_u + 17.0, lower_v, 6.0, 15.0);
        }
        MapTier::Large | MapTier::Huge => {
            map.plaza(-23.0, upper_v, 13.5, 16.2);
            map.plaza(lower_u + 23.0, lower_v, 11.5, 16.2);
        }
    }
    if map.tier == MapTier::Huge {
        map.plaza(-96.0, 0.0, 11.0, 16.2);
        map.plaza(96.0, 0.0, 11.0, 16.2);
    }
}

/// Two hills with an oil derrick on top, two rocky crags, and rocks around them.
fn add_cliffs_and_derricks(map: &mut MapBuilder) {
    let s = map.scale;
    let size = s.clamp(0.82, 1.15);
    let (hill_u, hill_v) = map
        .tier
        .pick([(38.0, 30.0), (52.0, 44.0), (64.0, 54.0), (76.0, 64.0)]);
    let (crag_u, crag_v) = (46.0 * s, 102.0 * s);
    let hills = [map.at(hill_u, hill_v), map.at(-hill_u, -hill_v)];
    let crags = [map.at(-crag_u, crag_v), map.at(crag_u, -crag_v)];

    let hill_size = (13.5 * size, 10.5 * size);
    map.cliff(hills[0], hill_size, 3.4, Some(2.35));
    map.cliff(hills[1], hill_size, 3.4, Some(-0.79));
    for crag in crags {
        map.cliff(crag, (11.0 * size, 13.5 * size), 3.8, None);
    }

    // `(cliff, dx, dz, radius, height, angle)`
    for (cliff, dx, dz, radius, height, angle) in [
        (hills[0], -12.0, 10.0, 2.3, 1.3, 0.4),
        (hills[0], 12.0, -9.0, 2.0, 1.1, 1.2),
        (hills[1], 12.0, -10.0, 2.3, 1.3, 3.5),
        (hills[1], -12.0, 9.0, 2.0, 1.1, 4.3),
        (crags[0], 11.0, 9.0, 2.4, 1.4, 0.8),
        (crags[0], 9.0, -12.0, 2.1, 1.2, 2.1),
        (crags[1], -11.0, -9.0, 2.4, 1.4, 3.9),
        (crags[1], -9.0, 12.0, 2.1, 1.2, 5.2),
    ] {
        let at = [cliff[0] + dx * size, cliff[1] + dz * size];
        map.rock(at, radius, height, angle);
    }
    map.rock([90.0 * s, 146.0 * s], 1.8, 0.9, 0.9);
    map.rock([166.0 * s, 110.0 * s], 1.8, 0.9, 4.0);
    map.rock([106.0 * s, 184.0 * s], 2.0, 1.1, 1.7);
    map.rock([150.0 * s, 72.0 * s], 2.0, 1.1, 4.8);

    for hill in hills {
        map.building(OilDerrick, hill);
    }
    if map.tier >= MapTier::Medium {
        map.building(OilDerrick, map.at(-36.0 * s, 68.0 * s));
        map.building(OilDerrick, map.at(36.0 * s, -68.0 * s));
    }
    if map.tier >= MapTier::Large {
        map.building(OilDerrick, map.at(74.0 * s, -27.0 * s));
        map.building(OilDerrick, map.at(-74.0 * s, 27.0 * s));
    }
    if map.tier >= MapTier::Huge {
        map.building(OilDerrick, map.at(-84.0, 72.0));
        map.building(OilDerrick, map.at(84.0, -72.0));
    }
}

/// 6, 12, 20 or 32 civilian buildings, depending on the map's size.
fn add_houses(map: &mut MapBuilder, layout: &Layout, (lower_u, lower_v): (f32, f32)) {
    let upper_v = layout.upper_in_v;
    if map.tier == MapTier::Small {
        map.houses(&[
            (-30.5, 9.5, CivilianLarge),
            (-30.5, -9.5, CivilianSmall),
            (30.5, -9.5, CivilianLarge),
            (30.5, 9.5, CivilianSmall),
            (-18.0, upper_v - 10.5, CivilianSmall),
            (lower_u + 16.0, lower_v + 10.5, CivilianSmall),
        ]);
        return;
    }

    map.houses(&[
        (-32.5, 10.0, CivilianLarge),
        (-17.0, 9.5, CivilianSmall),
        (-32.5, -10.0, CivilianSmall),
        (-17.0, -9.5, CivilianSmall),
        (32.5, -10.0, CivilianLarge),
        (17.0, -9.5, CivilianSmall),
        (32.5, 10.0, CivilianSmall),
        (17.0, 9.5, CivilianSmall),
        (-21.0, upper_v - 10.5, CivilianSmall),
        (-14.0, upper_v + 10.5, CivilianSmall),
        (lower_u + 18.0, lower_v + 10.5, CivilianSmall),
        (lower_u + 16.0, lower_v - 10.5, CivilianSmall),
    ]);
    if map.tier >= MapTier::Large {
        map.houses(&[
            (-31.5, 20.5, CivilianSmall),
            (-31.5, -20.5, CivilianSmall),
            (31.5, -20.5, CivilianSmall),
            (31.5, 20.5, CivilianSmall),
            (-31.0, upper_v - 10.5, CivilianLarge),
            (-25.0, upper_v + 10.5, CivilianSmall),
            (lower_u + 29.0, lower_v + 10.5, CivilianLarge),
            (lower_u + 27.0, lower_v - 10.5, CivilianSmall),
        ]);
    }
    if map.tier >= MapTier::Huge {
        map.houses(&[
            (-52.5, 11.5, CivilianLarge),
            (-52.5, -11.5, CivilianSmall),
            (52.5, -11.5, CivilianLarge),
            (52.5, 11.5, CivilianSmall),
            (-91.0, 10.5, CivilianLarge),
            (-102.0, 10.5, CivilianSmall),
            (-91.0, -10.5, CivilianSmall),
            (-102.0, -10.5, CivilianSmall),
            (91.0, -10.5, CivilianLarge),
            (102.0, -10.5, CivilianSmall),
            (91.0, 10.5, CivilianSmall),
            (102.0, 10.5, CivilianSmall),
        ]);
    }
}
