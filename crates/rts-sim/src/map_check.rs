//! Decides whether a map layout is fit to play, by the game's own rules.
//!
//! The generator throws away every layout that fails, and the tests hold the standard layouts to the
//! same rules. The answer must be the same on every platform, or a seed would give different maps to a
//! server and a browser. So nothing here runs the simulation; the sweep in `examples/map_sweep.rs`
//! also drives tanks across the maps.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::map_features::RoadKind;
use crate::map_layout::{self, MapLayout, Reachability};
use crate::pathfind::NavLayer;
use crate::placement_rule::placement_problem;
use crate::terrain::{footprint_tile_bounds, CivilianPlacement, MapMetadata, TerrainGrid};
use crate::types::{BuildingKind, TerrainCell, UnitKind};

/// The snapshot holds 1,024 buildings, and a full lobby needs its share.
pub const MAX_CIVILIAN_BUILDINGS: usize = 600;
/// How much longer one team's way to its enemies may be than another's.
pub const MAX_ROUTE_SPREAD: f32 = 0.03;
/// The same for the ways to the nearest derricks.
pub const MAX_DERRICK_SPREAD: f32 = 0.10;
/// Factory positions that each team needs within 40 tiles of its base.
pub const MIN_FACTORY_SITES: usize = 100;
/// Nearest enemy, in shares of the map's side.
pub const MIN_ENEMY_ROUTE: f32 = 0.42;
/// Shortest route to an enemy, compared with a straight line.
pub const MAX_DETOUR: f32 = 1.6;
/// Half width of the corridor that an army needs from base to base.
pub const ARMY_HALF_WIDTH: f32 = 2.6;
/// How much longer the route may be for an army than for a single Tank.
pub const MAX_ARMY_DETOUR: f32 = 1.35;
/// How much longer the second way to an enemy may be, once the narrowest point of the first is blocked.
pub const MAX_SECOND_ROUTE: f32 = 1.6;
/// Longest stretch, in tiles, that two tracks may run side by side.
pub const MAX_ROADS_SIDE_BY_SIDE: f32 = 34.0;
/// Least share of the map that is open ground.
pub const MIN_OPEN_SHARE: f32 = 0.3;

/// Measurements that the limits above apply to.
#[derive(Debug, Clone, Default)]
pub struct MapReport {
    pub route_spread: f32,
    pub derrick_spread: f32,
    pub factory_sites: usize,
    pub enemy_route: f32,
    pub detour: f32,
    pub army_detour: f32,
    pub second_route: f32,
    pub roads_side_by_side: f32,
    pub open_share: f32,
}

/// Checks `layout` against every rule. The error says which one it breaks.
pub fn check(layout: &MapLayout) -> Result<MapReport, String> {
    // The quickest rule first, as many attempts break it
    let side_by_side = roads_side_by_side(layout);
    if side_by_side > MAX_ROADS_SIDE_BY_SIDE {
        return Err(format!("roads side by side ({side_by_side:.3})"));
    }
    let report = measure(layout)?;
    let limits = [
        (
            "routes are uneven",
            report.route_spread,
            0.0,
            MAX_ROUTE_SPREAD,
        ),
        (
            "derricks are uneven",
            report.derrick_spread,
            0.0,
            MAX_DERRICK_SPREAD,
        ),
        (
            "no room to build",
            report.factory_sites as f32,
            MIN_FACTORY_SITES as f32,
            f32::MAX,
        ),
        (
            "enemies are too close",
            report.enemy_route,
            MIN_ENEMY_ROUTE,
            f32::MAX,
        ),
        ("route is a detour", report.detour, 0.0, MAX_DETOUR),
        (
            "route is too narrow",
            report.army_detour,
            0.0,
            MAX_ARMY_DETOUR,
        ),
        (
            "only one way in",
            report.second_route,
            0.0,
            MAX_SECOND_ROUTE,
        ),
        (
            "too little open ground",
            report.open_share,
            MIN_OPEN_SHARE,
            1.0,
        ),
    ];
    for (what, value, low, high) in limits {
        if !(low..=high).contains(&value) {
            return Err(format!("{what} ({value:.3})"));
        }
    }
    Ok(report)
}

/// Applies the rules that leave nothing to measure, and measures the rest.
pub fn measure(layout: &MapLayout) -> Result<MapReport, String> {
    let mut report = MapReport {
        roads_side_by_side: roads_side_by_side(layout),
        ..MapReport::default()
    };
    let (mut grid, meta, _) = map_layout::build(layout);
    check_buildings(&mut grid, &meta)?;
    if layout.teams.is_multiple_of(2) {
        check_symmetry(&grid, &meta, layout)?;
    }
    let open = grid
        .cells
        .iter()
        .filter(|&&c| c == TerrainCell::Open as u8 || c == TerrainCell::Crops as u8)
        .count();
    report.open_share = open as f32 / grid.cells.len() as f32;

    let side = grid.width;
    let tile = |x: f32, z: f32| (z as u32 * side + x as u32) as usize;
    let bases: Vec<(f32, f32)> = meta
        .spawn_regions
        .iter()
        .map(|s| (s.center_x, s.center_z))
        .collect();
    let tank = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
    let ground = open_tiles_for(&grid, tank, NavLayer::Tank);
    let needs_infantry = (0..meta.civilian_buildings.len())
        .any(|bi| layout.reachability_of(bi) == Reachability::Infantry);
    let inf_ground = needs_infantry.then(|| {
        let inf = UnitKind::Infantry.radius() + UnitKind::Infantry.footprint_clearance_margin();
        open_tiles_for(&grid, inf, NavLayer::Infantry)
    });
    let mut routes: Vec<(u32, u32)> = Vec::new();
    let mut derricks: Vec<Vec<u32>> = Vec::new();
    report.factory_sites = usize::MAX;
    for (t, &from) in bases.iter().enumerate() {
        let dist = distances(&ground, side, tile(from.0, from.1));
        let inf_dist = inf_ground
            .as_deref()
            .map(|g| distances(g, side, tile(from.0, from.1)));
        let to: Vec<u32> = bases
            .iter()
            .enumerate()
            .filter(|&(o, _)| o != t)
            .map(|(_, b)| dist[tile(b.0, b.1)])
            .collect();
        if to.contains(&u32::MAX) {
            return Err(format!("team {t} cannot reach every base"));
        }
        routes.push((*to.iter().min().unwrap_or(&0), to.iter().sum()));
        for (bi, b) in meta.civilian_buildings.iter().enumerate() {
            let reachable = match layout.reachability_of(bi) {
                Reachability::Tank => nearest(&grid, &dist, b) != u32::MAX,
                Reachability::Infantry => {
                    nearest(&grid, inf_dist.as_deref().unwrap(), b) != u32::MAX
                }
                Reachability::Air => has_heli_landing_spot(&grid, &ground, b),
            };
            if !reachable {
                return Err(format!("no way to {:?} at {}, {}", b.kind, b.x, b.z));
            }
        }
        let mut to_derricks: Vec<u32> = meta
            .civilian_buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind.is_oil_derrick())
            .map(|(bi, b)| match layout.reachability_of(bi) {
                Reachability::Tank => nearest(&grid, &dist, b),
                Reachability::Infantry => nearest(&grid, inf_dist.as_deref().unwrap(), b),
                Reachability::Air => ((b.x - from.0).hypot(b.z - from.1) * 10.0).round() as u32,
            })
            .collect();
        to_derricks.sort_unstable();
        to_derricks.truncate(3);
        derricks.push(to_derricks);
        report.factory_sites = report.factory_sites.min(factory_sites(&grid, from));
        if t == 0 {
            measure_routes(&grid, &bases, &ground, &dist, &mut report)?;
        }
    }
    report.route_spread =
        spread(routes.iter().map(|r| r.0)).max(spread(routes.iter().map(|r| r.1)));
    report.derrick_spread = (0..derricks[0].len())
        .map(|k| spread(derricks.iter().map(|d| d[k])))
        .fold(0.0, f32::max);
    Ok(report)
}

fn spread(values: impl Iterator<Item = u32> + Clone) -> f32 {
    let low = values.clone().min().unwrap_or(1).max(1);
    values.max().unwrap_or(1) as f32 / low as f32 - 1.0
}

/// Every building must stand where the engine lets one stand, in the order they are placed.
fn check_buildings(grid: &mut TerrainGrid, meta: &MapMetadata) -> Result<(), String> {
    let buildings = &meta.civilian_buildings;
    // The renderer holds this many of each kind
    let count = |kind| buildings.iter().filter(|b| b.kind == kind).count();
    if buildings.len() > MAX_CIVILIAN_BUILDINGS
        || count(BuildingKind::CivilianSmall) > 512
        || count(BuildingKind::CivilianBlock) > 256
        || count(BuildingKind::CivilianTower) > 256
        || count(BuildingKind::OilDerrick) > 64
    {
        return Err(format!("too many buildings: {}", buildings.len()));
    }
    for (i, b) in buildings.iter().enumerate() {
        let (fx, fz) = b.footprint();
        if !grid.can_place_footprint(b.x, b.z, (fx, fz)) {
            return Err(format!("{:?} at {}, {} is illegal", b.kind, b.x, b.z));
        }
        let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(b.x, b.z, fx, fz);
        let touches_road = (min_z..=max_z).any(|iz| {
            (min_x..=max_x).any(|ix| grid.cell_at(ix as u32, iz as u32) == TerrainCell::Road)
        });
        if touches_road {
            return Err(format!("{:?} at {}, {} is on road", b.kind, b.x, b.z));
        }
        grid.set_building_footprint(i as u32 + 1, b.x, b.z, fx, fz, true);
    }
    Ok(())
}

/// Every tile and building must have its opposite after a half turn, and after a quarter turn for four
/// teams. Opposite buildings are of the same kind, but
/// may be different models, so tiles under buildings are not compared.
fn check_symmetry(
    grid: &TerrainGrid,
    meta: &MapMetadata,
    layout: &MapLayout,
) -> Result<(), String> {
    let n = grid.width as usize;
    let quarter = meta.team_count == 4;
    for z in 0..n {
        for x in 0..n {
            let cell = grid.cells[z * n + x];
            let opposite = if quarter {
                x * n + (n - 1 - z)
            } else {
                (n - 1 - z) * n + (n - 1 - x)
            };
            if cell != grid.cells[opposite] {
                return Err(format!(
                    "tile {x}, {z} differs from its opposite: {cell} and {}",
                    grid.cells[opposite]
                ));
            }
        }
    }
    let side = grid.width as f32;
    let buildings = &meta.civilian_buildings;
    for (bi, b) in buildings.iter().enumerate() {
        let (x, z) = if quarter {
            (side - b.z, b.x)
        } else {
            (side - b.x, side - b.z)
        };
        let reach = layout.reachability_of(bi);
        let Some((oi, _)) = buildings
            .iter()
            .enumerate()
            .find(|(_, o)| o.kind == b.kind && (o.x - x).abs() < 0.01 && (o.z - z).abs() < 0.01)
        else {
            return Err(format!("{:?} at {}, {} has no opposite", b.kind, b.x, b.z));
        };
        if layout.reachability_of(oi) != reach {
            return Err(format!(
                "{:?} at {}, {} has asymmetric reachability ({:?} vs {:?})",
                b.kind,
                b.x,
                b.z,
                reach,
                layout.reachability_of(oi)
            ));
        }
    }
    Ok(())
}

/// Tiles where a round unit of this radius can stand on `layer`.
pub fn open_tiles_for(grid: &TerrainGrid, radius: f32, layer: NavLayer) -> Vec<bool> {
    let side = grid.width;
    (0..side * side)
        .map(|i| {
            grid.is_footprint_passable(
                (i % side) as f32 + 0.5,
                (i / side) as f32 + 0.5,
                radius,
                layer,
            )
        })
        .collect()
}

/// Tiles where a round Tank-layer unit of this radius can stand.
pub fn open_tiles(grid: &TerrainGrid, radius: f32) -> Vec<bool> {
    open_tiles_for(grid, radius, NavLayer::Tank)
}

/// Whether a Helicopter can land within 12 tiles of `b` using the engine's landing surface rules.
fn has_heli_landing_spot(grid: &TerrainGrid, tank_ground: &[bool], b: &CivilianPlacement) -> bool {
    const R: i32 = 12;
    let cx = b.x as i32;
    let cz = b.z as i32;
    for dz in -R..=R {
        for dx in -R..=R {
            if dx * dx + dz * dz > R * R {
                continue;
            }
            let (tx, tz) = (cx + dx, cz + dz);
            if !grid.in_bounds(tx, tz) {
                continue;
            }
            let idx = grid.index(tx as u32, tz as u32);
            if !tank_ground[idx] {
                continue;
            }
            if matches!(
                TerrainCell::from_u8(grid.cells[idx]),
                TerrainCell::Open
                    | TerrainCell::Crops
                    | TerrainCell::FlattenedCrops
                    | TerrainCell::Road
            ) {
                return true;
            }
        }
    }
    false
}

/// Shortest route lengths from `origin`, in tenths of a tile. Steps go in 16 directions: with only 8, a
/// route's length depends on its compass direction by up to 8%, which would make a map for three teams
/// look unfair.
pub fn distances(open: &[bool], side: u32, origin: usize) -> Vec<u32> {
    let side = side as i32;
    let mut dist = vec![u32::MAX; open.len()];
    dist[origin] = 0;
    let mut queue = BinaryHeap::from([Reverse((0u32, origin))]);
    let steps: Vec<(i32, i32, u32)> = (-2i32..=2)
        .flat_map(|dz| (-2i32..=2).map(move |dx| (dx, dz)))
        .filter_map(|(dx, dz)| match (dx.abs(), dz.abs()) {
            (0, 1) | (1, 0) => Some((dx, dz, 10)),
            (1, 1) => Some((dx, dz, 14)),
            (1, 2) | (2, 1) => Some((dx, dz, 22)),
            _ => None,
        })
        .collect();
    while let Some(Reverse((d, i))) = queue.pop() {
        if d > dist[i] {
            continue;
        }
        let (x, z) = (i as i32 % side, i as i32 / side);
        for &(dx, dz, cost) in &steps {
            let (nx, nz) = (x + dx, z + dz);
            if !(0..side).contains(&nx) || !(0..side).contains(&nz) {
                continue;
            }
            let n = (nz * side + nx) as usize;
            // A long step also crosses the two tiles beside its midpoint
            let (hx, hz) = (dx / 2, dz / 2);
            let clear = open[n]
                && (cost != 22
                    || (open[((z + hz) * side + x + hx) as usize]
                        && open[((nz - hz) * side + nx - hx) as usize]));
            if clear && d + cost < dist[n] {
                dist[n] = d + cost;
                queue.push(Reverse((d + cost, n)));
            }
        }
    }
    dist
}

/// Shortest distance to where a Tank can stand within 3 tiles of the building's walls.
fn nearest(grid: &TerrainGrid, dist: &[u32], b: &CivilianPlacement) -> u32 {
    let (fx, fz) = b.footprint();
    let r = (i32::from(fx.max(fz)) + 1) / 2 + 3;
    let near = (-r..=r).flat_map(|dz| (-r..=r).map(move |dx| (b.x as i32 + dx, b.z as i32 + dz)));
    near.filter(|&(x, z)| grid.in_bounds(x, z))
        .map(|(x, z)| dist[grid.index(x as u32, z as u32)])
        .min()
        .unwrap_or(u32::MAX)
}

/// Positions within 40 tiles of a base where a Factory may stand.
fn factory_sites(grid: &TerrainGrid, base: (f32, f32)) -> usize {
    let around = |c: f32| (c - 40.0).max(0.0) as u32..=((c + 40.0) as u32).min(grid.width - 1);
    around(base.1)
        .flat_map(|z| around(base.0).map(move |x| (x as f32, z as f32)))
        .filter(|&(x, z)| (x - base.0).powi(2) + (z - base.1).powi(2) <= 1600.0)
        .filter(|&(x, z)| {
            placement_problem(grid, std::iter::empty(), BuildingKind::Factory, x, z, 0).is_none()
        })
        .count()
}

/// Follows the first team's routes to its nearest enemy.
fn measure_routes(
    grid: &TerrainGrid,
    bases: &[(f32, f32)],
    ground: &[bool],
    dist: &[u32],
    report: &mut MapReport,
) -> Result<(), String> {
    let side = grid.width;
    let tile = |p: (f32, f32)| (p.1 as u32 * side + p.0 as u32) as usize;
    let from = tile(bases[0]);
    let Some(&enemy) = bases[1..].iter().min_by_key(|&&b| dist[tile(b)]) else {
        return Ok(());
    };
    let to = tile(enemy);
    let route = dist[to] as f32;
    let straight = ((enemy.0 - bases[0].0).powi(2) + (enemy.1 - bases[0].1).powi(2)).sqrt();
    report.enemy_route = route / 10.0 / side as f32;
    report.detour = route / 10.0 / straight;

    let wide = distances(&open_tiles(grid, ARMY_HALF_WIDTH), side, from);
    if wide[to] == u32::MAX {
        return Err("no route for an army".into());
    }
    report.army_detour = wide[to] as f32 / route;

    // Block the narrowest point of the route, away from both bases, and look for another way
    let path = trace(dist, side, to);
    let inner = &path[path.len() / 6..path.len() - path.len() / 6];
    let room = |i: usize| {
        let (x, z) = (i as i32 % side as i32, i as i32 / side as i32);
        let mut best = 144;
        for dz in -12..=12 {
            for dx in -12i32..=12 {
                let open = grid.in_bounds(x + dx, z + dz)
                    && ground[grid.index((x + dx) as u32, (z + dz) as u32)];
                if !open {
                    best = best.min(dx * dx + dz * dz);
                }
            }
        }
        best
    };
    let Some(&narrow) = inner.iter().min_by_key(|&&i| room(i)) else {
        return Ok(());
    };
    let radius = (room(narrow) as f32).sqrt() + 4.0;
    let (nx, nz) = ((narrow as u32 % side) as f32, (narrow as u32 / side) as f32);
    let blocked: Vec<bool> = ground
        .iter()
        .enumerate()
        .map(|(i, &open)| {
            let (x, z) = ((i as u32 % side) as f32, (i as u32 / side) as f32);
            open && (x - nx).powi(2) + (z - nz).powi(2) > radius * radius
        })
        .collect();
    let second = distances(&blocked, side, from)[to];
    if second == u32::MAX {
        return Err("only one way in".into());
    }
    report.second_route = second as f32 / route;
    Ok(())
}

/// Tiles of a shortest route back from `to`.
fn trace(dist: &[u32], side: u32, to: usize) -> Vec<usize> {
    let mut path = vec![to];
    let mut i = to;
    while dist[i] > 0 {
        let (x, z) = (i as i32 % side as i32, i as i32 / side as i32);
        let near = (-2..=2).flat_map(|dz| (-2..=2).map(move |dx| (x + dx, z + dz)));
        let next = near
            .filter(|&(x, z)| (0..side as i32).contains(&x) && (0..side as i32).contains(&z))
            .map(|(x, z)| (z * side as i32 + x) as usize)
            .min_by_key(|&n| dist[n]);
        match next {
            Some(n) if dist[n] < dist[i] => i = n,
            _ => break,
        }
        path.push(i);
    }
    path
}

/// Longest stretch on which two dirt tracks run beside each other with less than 3 tiles between them,
/// away from the bases, where all tracks meet.
fn roads_side_by_side(layout: &MapLayout) -> f32 {
    const NEAR_BASE: f32 = 40.0;
    let gap = |p: [f32; 2], q: [f32; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
    let tracks: Vec<_> = layout
        .roads
        .iter()
        .filter(|r| r.kind == RoadKind::DirtTrack)
        .collect();
    let mut longest = 0.0f32;
    for (i, a) in tracks.iter().enumerate() {
        for (j, b) in tracks.iter().enumerate() {
            if i == j {
                continue;
            }
            let limit = (a.width + b.width) * 0.5 + 3.0;
            let mut run = 0.0;
            for w in a.points.windows(2) {
                let middle = [(w[0][0] + w[1][0]) * 0.5, (w[0][1] + w[1][1]) * 0.5];
                let beside = layout.bases.iter().all(|&q| gap(middle, q) > NEAR_BASE)
                    && b.points
                        .windows(2)
                        .any(|s| segment_distance(middle, s[0], s[1]) < limit);
                run = if beside { run + gap(w[0], w[1]) } else { 0.0 };
                longest = longest.max(run);
            }
        }
    }
    longest
}

fn segment_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (x, z) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * x + (p[1] - a[1]) * z) / (x * x + z * z).max(1e-6)).clamp(0.0, 1.0);
    ((p[0] - a[0] - x * t).powi(2) + (p[1] - a[1] - z * t).powi(2)).sqrt()
}
