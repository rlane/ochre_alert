//! Turns a match seed into a [`MapLayout`].
//!
//! Each map has a recipe that chooses the shape of the map and then furnishes it, always for one team's
//! share, which is copied to the others. [`check`](crate::map_check::check) then judges the result by the
//! game's own rules. A layout that fails is thrown away and another attempt made, in a fixed order, so a
//! seed always ends at the same map. If no attempt passes, the seed gets the standard layout.
//!
//! `docs/maps/SEEDED_MAPS.md` explains the design. Raise [`GENERATOR_VERSION`] with every change that
//! gives an existing seed a different map.

mod alpine;
mod city;
mod farm;
mod great_lake;
mod high_rim_basin;
mod industrial_canals;
mod kit;
mod pacific_atoll;
mod red_rock_mesa;
mod timberline;

use crate::civilian;
use crate::farm_roads;
use crate::map_check;
use crate::map_features::{CropKind, RoadKind};
use crate::map_layout::{
    standard_layout, BridgeEntry, BuildingEntry, CliffEntry, CropRuns, FieldEntry, FordEntry,
    MapLayout, RoadEntry, SquareEntry, VillageEntry, WaterBodyEntry,
};
use crate::types::{MapId, MAP_SIZES, MAP_TEAM_COUNTS};
use kit::{Dice, Draft, Frame, Point, Rng, HILL_HEIGHT, HILL_RADIUS};

/// Part of every share code. The same seed may give a different map under another version.
pub const GENERATOR_VERSION: u8 = 5;

/// Each attempt as `(structure, scatter, cautious)`: first other furniture on the same map, then other
/// maps, and at last maps closer to the middle of every range.
const ATTEMPTS: [(u64, u64, bool); 10] = [
    (0, 0, false),
    (0, 1, false),
    (1, 0, false),
    (2, 0, false),
    (3, 0, false),
    (4, 0, false),
    (5, 0, false),
    (6, 0, true),
    (7, 0, true),
    (8, 0, true),
];

/// How many layouts a seed may try before it gets the standard one.
pub const ATTEMPT_COUNT: usize = ATTEMPTS.len();

type ForestFn = Box<dyn Fn(&Draft, Point) -> bool>;

struct Recipe {
    draft: Draft,
    /// Whether a tree stands at a point of open ground.
    forest: Option<ForestFn>,
}

/// Oil Derricks for each team. The seed never changes this: it decides how rich a map is.
fn derricks_per_team(map: MapId, teams: u8, size: u32) -> usize {
    let row = match size {
        192 => [2, 1, 1],
        256 => [3, 2, 2],
        320 => [4, 2, 3],
        _ => [5, 3, 3],
    };
    let count = row[usize::from(teams.clamp(2, 4)) - 2];
    match (map, teams, size) {
        (MapId::AlpineVillage, 3, 256) | (MapId::UrbanDesert, 3, 192) => 1,
        (MapId::UrbanDesert, ..) => count + 1,
        _ => count,
    }
}

/// Generates the layout that `seed` stands for, or returns `None` if `map` has no layout for these
/// settings. The result has passed every check, or is the standard layout.
pub fn generate(map: MapId, seed: u64, teams: u8, size: u32) -> Option<MapLayout> {
    if !MAP_TEAM_COUNTS.contains(&teams) || !MAP_SIZES.contains(&size) {
        return None;
    }
    for attempt in 1..=ATTEMPT_COUNT {
        if let Ok(layout) = try_attempt(map, seed, teams, size, attempt) {
            return Some(layout);
        }
    }
    let mut layout = standard_layout(map, teams, size)?;
    layout.seed = seed;
    Some(layout)
}

/// Makes and checks a single attempt, counted from 1.
pub fn try_attempt(
    map: MapId,
    seed: u64,
    teams: u8,
    size: u32,
    attempt: usize,
) -> Result<MapLayout, String> {
    let mut layout = draft_attempt(map, seed, teams, size, attempt)?;
    civilian::dress(&mut layout);
    if map == MapId::Farmland {
        farm_roads::connect(&mut layout);
    }
    map_check::check(&layout)?;
    Ok(layout)
}

fn draft_attempt(
    map: MapId,
    seed: u64,
    teams: u8,
    size: u32,
    attempt: usize,
) -> Result<MapLayout, String> {
    let (structure, scatter, cautious) = ATTEMPTS[attempt - 1];
    let mut key = Rng::new(seed ^ (u64::from(GENERATOR_VERSION) << 56), map.id());
    let key = key.next() ^ (u64::from(teams) << 40) ^ (u64::from(size) << 48);
    let structure = Rng::new(key ^ structure, "structure").next();
    let dice = Dice {
        structure,
        scatter: Rng::new(structure ^ scatter, "scatter").next(),
        cautious,
    };
    let recipe = match map {
        MapId::AlpineVillage => alpine::recipe(&dice, teams, size)?,
        MapId::UrbanDesert => city::recipe(&dice, teams, size)?,
        MapId::Farmland => farm::recipe(&dice, teams, size)?,
        MapId::Timberline => timberline::recipe(&dice, teams, size)?,
        MapId::HighRimBasin => high_rim_basin::recipe(&dice, teams, size)?,
        MapId::IndustrialCanals => industrial_canals::recipe(&dice, teams, size)?,
        MapId::RedRockMesa => red_rock_mesa::recipe(&dice, teams, size)?,
        MapId::GreatLake => great_lake::recipe(&dice, teams, size)?,
        MapId::PacificAtoll => pacific_atoll::recipe(&dice, teams, size)?,
    };
    let frame = Frame {
        centre: f64::from(size) * 0.5,
        quarter_turns: dice.pick("quarter turns", &[0, 1, 2, 3]),
        mirrored: dice.pick("mirror", &[false, true]),
    };
    let mut layout = finish(&recipe, frame);
    layout.map = map;
    layout.seed = seed;
    layout.attempt = attempt as u8;
    layout.generator_version = GENERATOR_VERSION;
    layout.hill_phase = dice.knob("hills", 0.0, kit::TAU) as f32;
    Ok(layout)
}

/// Converts a finished draft into world coordinates and exact tiles.
fn finish(recipe: &Recipe, frame: Frame) -> MapLayout {
    let d = &recipe.draft;
    let point = |p: Point| frame.point(p);
    let derricks: Vec<Point> = d
        .buildings
        .iter()
        .filter(|b| b.0.is_oil_derrick())
        .map(|b| b.1)
        .collect();
    let forest = tile_runs(d, frame, 1, |p| {
        let tree = recipe.forest.as_ref().is_some_and(|f| f(d, p))
            && d.base_distance(p) >= 26.0
            && !derricks
                .iter()
                .any(|&q| kit::dist(p, q) < d.derrick_forest_clearance);
        usize::from(tree)
    });
    let crops = tile_runs(d, frame, 2, |p| {
        let Some(f) = d.fields.iter().find(|f| f.contains(p, 0.0)) else {
            return 0;
        };
        if !farm::field_ground(d, p) || recipe.forest.as_ref().is_some_and(|tree| tree(d, p)) {
            return 0;
        }
        1 + usize::from(f.kind == CropKind::Corn)
    });
    let [grain, corn] = crops.try_into().unwrap_or_default();
    MapLayout {
        generator_version: 0,
        map: MapId::default(),
        seed: 0,
        attempt: 0,
        teams: d.teams as u8,
        size: d.size,
        bases: d.bases.iter().map(|&b| point(b)).collect(),
        hill_phase: 0.0,
        rivers: d
            .rivers
            .iter()
            .map(|r| {
                let snapped = r.points.iter().map(|&[u, v, w]| {
                    let [x, z] = point([u, v]);
                    [x, z, ((w * 64.0).round() / 64.0) as f32]
                });
                snapped.collect()
            })
            .collect(),
        ocean_base: d.ocean_base,
        water_bodies: d
            .water_bodies
            .iter()
            .map(|wb| WaterBodyEntry {
                c: point(wb.p),
                rx: wb.rx as f32,
                rz: wb.rz as f32,
                angle_rad: frame.angle(wb.angle),
                polygon: wb.polygon.iter().map(|&pt| point(pt)).collect(),
                is_island: wb.is_island,
            })
            .collect(),
        bridges: d
            .bridges
            .iter()
            .map(|b| BridgeEntry {
                a: point(b.a),
                b: point(b.b),
                width: b.width as f32,
                ramp_len: 3.2,
                infantry_only: b.infantry_only,
                destructible: b.destructible,
            })
            .collect(),
        roads: joined_roads(d)
            .into_iter()
            .map(|(points, half_width, kind)| RoadEntry {
                kind,
                width: (half_width * 2.0) as f32,
                points: points.into_iter().map(point).collect(),
            })
            .collect(),
        buildings: d
            .buildings
            .iter()
            .map(|&(kind, p)| {
                let [x, z] = frame.building(p);
                BuildingEntry::new(kind, x, z)
            })
            .collect(),
        forest_runs: forest.into_iter().next().unwrap_or_default(),
        crop_runs: CropRuns { grain, corn },
        fields: d
            .fields
            .iter()
            .map(|f| FieldEntry {
                c: point(f.p),
                half: f.half.map(|h| h as f32),
                row_angle_rad: frame.angle(f.angle),
                kind: f.kind,
            })
            .collect(),
        village: d.village_square.map(|r| VillageEntry {
            square_radius: r as f32,
        }),
        cliffs: d
            .hills
            .iter()
            .map(|h| CliffEntry {
                c: point(h.p),
                rx: HILL_RADIUS as f32,
                rz: HILL_RADIUS as f32,
                angle_rad: 0.0,
                top_height: HILL_HEIGHT as f32,
                ramp_angle_rad: Some(frame.angle(kit::atan2(h.ramp[1], h.ramp[0]))),
                extra_ramps: Vec::new(),
                polygon: Vec::new(),
                ramp_portals: Vec::new(),
                allow_spawn: false,
                flat_top: false,
            })
            .chain(d.cliffs.iter().map(|c| {
                let mut ramps = c.ramps.iter().map(|&a| frame.angle(a));
                let ramp_angle_rad = ramps.next();
                let extra_ramps = ramps.collect();
                CliffEntry {
                    c: point(c.p),
                    rx: c.rx as f32,
                    rz: c.rz as f32,
                    angle_rad: frame.angle(c.angle),
                    top_height: c.top_height as f32,
                    ramp_angle_rad,
                    extra_ramps,
                    polygon: c.polygon.iter().map(|&pt| point(pt)).collect(),
                    ramp_portals: c
                        .ramp_portals
                        .iter()
                        .map(|&[u, v, hw]| {
                            let [x, z] = point([u, v]);
                            [x, z, hw as f32]
                        })
                        .collect(),
                    allow_spawn: c.allow_spawn,
                    flat_top: c.flat_top,
                }
            }))
            .collect(),
        squares: d
            .squares
            .iter()
            .map(|&(p, angle)| {
                let [x, z] = point(p);
                // Along the map's edges, any quarter turn looks the same
                let a = f64::from(frame.angle(angle));
                let quarter = kit::PI / 2.0;
                let a = a - (a / quarter).round() * quarter;
                SquareEntry::Turned([x, z, if a.abs() < 1e-3 { 0.0 } else { a as f32 }])
            })
            .collect(),
        fords: d
            .fords
            .iter()
            .map(|f| FordEntry {
                a: point(f.a),
                b: point(f.b),
                width: f.width as f32,
            })
            .collect(),
        building_reach: d.building_reach.clone(),
    }
}

/// Rows `[z, x_start, length]` of the tiles for which `kind` returns 1, 2, … Two and four teams get
/// exact copies of one share.
fn tile_runs(
    d: &Draft,
    frame: Frame,
    kinds: usize,
    kind: impl Fn(Point) -> usize,
) -> Vec<Vec<[u32; 3]>> {
    let n = d.size;
    let at = |x: u32, z: u32| (z * n + x) as usize;
    let mut tiles = vec![0u8; (n * n) as usize];
    let (width, height) = match d.teams {
        2 => (n, n / 2),
        4 => (n / 2, n / 2),
        _ => (n, n),
    };
    for z in 0..height {
        for x in 0..width {
            let k = kind(frame.tile(x, z)) as u8;
            tiles[at(x, z)] = k;
            if d.teams.is_multiple_of(2) {
                tiles[at(n - 1 - x, n - 1 - z)] = k;
            }
            if d.teams == 4 {
                tiles[at(n - 1 - z, x)] = k;
                tiles[at(z, n - 1 - x)] = k;
            }
        }
    }
    let mut runs = vec![Vec::new(); kinds];
    for (z, row) in tiles.chunks(n as usize).enumerate() {
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            if run[0] > 0 {
                runs[usize::from(run[0]) - 1].push([z as u32, x, run.len() as u32]);
            }
            x += run.len() as u32;
        }
    }
    runs
}

/// Roads, with a shared point wherever two paved centrelines cross, which is how
/// `compute_road_junctions` finds junctions.
fn joined_roads(d: &Draft) -> Vec<(Vec<Point>, f64, RoadKind)> {
    let paved = |k: RoadKind| k != RoadKind::DirtTrack;
    d.roads
        .iter()
        .enumerate()
        .map(|(i, road)| {
            if !paved(road.kind) {
                return (road.points.clone(), road.half_width, road.kind);
            }
            let mut points: Vec<(f64, Point)> = road
                .points
                .iter()
                .enumerate()
                .map(|(s, &p)| (s as f64, p))
                .collect();
            for (j, other) in d.roads.iter().enumerate() {
                if i == j || !paved(other.kind) {
                    continue;
                }
                for (s, a) in road.points.windows(2).enumerate() {
                    for b in other.points.windows(2) {
                        if let Some(t) = crossing(a, b) {
                            points.push((s as f64 + t.clamp(0.0, 1.0), kit::lerp(a[0], a[1], t)));
                        }
                    }
                }
            }
            points.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut joined: Vec<Point> = Vec::with_capacity(points.len());
            for (_, p) in points {
                if joined.last().is_none_or(|&q| kit::dist(p, q) > 0.3) {
                    joined.push(p);
                }
            }
            (joined, road.half_width, road.kind)
        })
        .collect()
}

/// How far along `a` the segment `b` crosses it.
fn crossing(a: &[Point], b: &[Point]) -> Option<f64> {
    let (x1, y1) = (a[1][0] - a[0][0], a[1][1] - a[0][1]);
    let (x2, y2) = (b[1][0] - b[0][0], b[1][1] - b[0][1]);
    let k = x1 * y2 - y1 * x2;
    if k.abs() < 1e-6 {
        return None;
    }
    let (dx, dy) = (b[0][0] - a[0][0], b[0][1] - a[0][1]);
    let (t, u) = ((dx * y2 - dy * x2) / k, (dx * y1 - dy * x1) / k);
    let on = -0.001..1.001;
    (on.contains(&t) && on.contains(&u)).then_some(t)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashSet};
    use std::sync::Mutex;

    use super::*;

    fn combinations() -> Vec<(MapId, u8, u32)> {
        MapId::ALL
            .into_iter()
            .flat_map(|m| MAP_TEAM_COUNTS.flat_map(move |t| MAP_SIZES.map(|s| (m, t, s))))
            .collect()
    }

    /// Generates `seeds` maps for every combination, on several threads.
    fn generate_all(
        seeds: std::ops::RangeInclusive<u64>,
    ) -> BTreeMap<(String, u8, u32), Vec<MapLayout>> {
        let mut jobs = combinations();
        jobs.sort_by_key(|&(_, _, size)| size); // the slow ones first
        let (jobs, found) = (Mutex::new(jobs), Mutex::new(BTreeMap::new()));
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| loop {
                    let Some((map, teams, size)) = jobs.lock().unwrap().pop() else {
                        break;
                    };
                    let layouts = seeds
                        .clone()
                        .map(|seed| generate(map, seed, teams, size).unwrap())
                        .collect();
                    found
                        .lock()
                        .unwrap()
                        .insert((map.id().to_string(), teams, size), layouts);
                });
            }
        });
        found.into_inner().unwrap()
    }

    #[test]
    fn every_combination_gets_different_maps_with_the_same_number_of_derricks() {
        for (name, layouts) in generate_all(1..=3) {
            let (map, teams, size) = (layouts[0].map, name.1, name.2);
            let derricks = |l: &MapLayout| {
                l.buildings
                    .iter()
                    .filter(|b| b.kind.is_oil_derrick())
                    .count()
            };
            let standard = standard_layout(map, teams, size).unwrap();
            let mut maps = HashSet::new();
            for l in &layouts {
                assert_eq!(derricks(l), derricks(&standard), "{name:?} seed {}", l.seed);
                assert_eq!((l.map, l.teams, l.size), (map, teams, size));
                assert!(
                    !l.is_standard(),
                    "{name:?} seed {} fell back to the standard layout",
                    l.seed
                );
                map_check::check(l).unwrap();
                maps.insert(l.encode());
            }
            assert_eq!(
                maps.len(),
                layouts.len(),
                "{name:?}: two seeds gave the same map"
            );
        }
    }

    /// A change here gives existing seeds other maps: raise `GENERATOR_VERSION` once the generator has
    /// been released. `tools/check-map-parity.mjs` compares the WASM build against the same file.
    #[test]
    fn seeds_keep_their_maps() {
        let got: BTreeMap<String, String> = generate_all(81_732..=81_732)
            .into_iter()
            .map(|((map, teams, size), l)| {
                (
                    format!("{map}/{teams}/{size}"),
                    format!("{:016x}", MapLayout::tile_hash(&l[0].encode())),
                )
            })
            .collect();
        let want: BTreeMap<String, String> =
            serde_json::from_str(include_str!("../../maps/generated-hashes.json")).unwrap();
        assert_eq!(
            got,
            want,
            "update maps/generated-hashes.json to:\n{}",
            serde_json::to_string_pretty(&got).unwrap()
        );
    }

    #[test]
    fn unsupported_settings_have_no_layout() {
        assert_eq!(generate(MapId::Farmland, 1, 5, 256), None);
        assert_eq!(generate(MapId::Farmland, 1, 2, 512), None);
    }

    #[test]
    fn urban_desert_seeded_maps_include_flank_oasis_forest_cover() {
        for &size in &[256u32, 320, 384] {
            for seed in 1u64..=6 {
                let layout = generate(MapId::UrbanDesert, seed, 2, size).unwrap();
                let forest_tiles: u32 = layout.forest_runs.iter().map(|r| r[2]).sum();
                assert!(
                    forest_tiles >= 60,
                    "urban_desert/2/{size} seed {seed} should include oasis park forest cover, got {forest_tiles} tiles"
                );
            }
        }
    }
}
