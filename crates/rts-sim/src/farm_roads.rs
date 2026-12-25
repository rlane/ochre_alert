//! Dirt roads from the lanes of Farmland to its farmsteads and landmarks.
//!
//! This runs on finished layouts, because it depends on which buildings are landmarks and on the
//! size of every model. A road that one team gets, the others get too, at the same place of their
//! share. The search uses whole numbers and the rest nothing that differs between platforms: a
//! browser must find the same roads as the server.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::map_features::RoadKind;
use crate::map_layout::{self, MapLayout, RoadEntry};
use crate::types::{BuildingKind, TerrainCell};

type Point = [f64; 2];

/// Not a round number: tiles exactly on the edge of a road could be painted for one team only. Half of
/// this is the root of 21/8, a distance no tile has from a line between two points of the `SNAP` grid.
const WIDTH: f64 = 3.240_370_349_203_93;
/// Free ground between a road's edge and any building.
const VERGE: f64 = 1.0;
/// Free ground between a road's edge and water or steep slopes.
const SHORE: f64 = 1.5;
/// Roads keep this far from the middle of a base, where there must be room to build.
const BASE_RADIUS: f64 = 27.0;
/// Longest detour worth building, in tenths of a tile of open ground.
const MAX_COST: u32 = 900;
/// Cost of a step, in tenths of a tile. Roads rather go around woods and fields.
const OPEN: u32 = 10;
const CROPS: u32 = 14;
const FOREST: u32 = 22;
/// Positions in layouts are multiples of this.
const SNAP: f64 = 1.0 / 64.0;

/// Joins every farmstead and landmark of `layout` to the nearest road, as far as there is a way.
pub(crate) fn connect(layout: &mut MapLayout) {
    let mut planner = Planner::new(layout);
    let mut waiting: Vec<usize> = (0..layout.buildings.len())
        .filter(|&i| is_major(layout, i))
        .collect();
    while !waiting.is_empty() {
        // The nearest first, so that those further away can join its road
        let distance = |&i: &usize| planner.nearest_road(planner.position(i)).0;
        let Some(next) = (0..waiting.len()).min_by(|&a, &b| {
            let (a, b) = (&waiting[a], &waiting[b]);
            distance(a).total_cmp(&distance(b)).then(a.cmp(b))
        }) else {
            break;
        };
        let building = waiting.swap_remove(next);
        let copies = planner.copies_of(building);
        waiting.retain(|i| !copies.contains(i));
        if let Some(road) = planner.plan(building, &copies) {
            planner.add(&road);
        }
    }
    layout.roads.extend(planner.new_roads);
}

/// Whether a road leads to building `i`.
pub(crate) fn is_major(layout: &MapLayout, i: usize) -> bool {
    let b = &layout.buildings[i];
    matches!(
        b.kind,
        BuildingKind::CivilianLarge | BuildingKind::CivilianBlock
    ) || b.look.design().is_some_and(|d| d.is_landmark)
}

struct Planner {
    size: usize,
    centre: f64,
    /// Cosine and sine of the angle from the first team to each.
    turns: Vec<Point>,
    /// Middle and half size of each building.
    buildings: Vec<(Point, Point)>,
    cells: Vec<TerrainCell>,
    /// Tiles that no road may touch, whatever it leads to.
    is_closed: Vec<bool>,
    /// How many buildings, counting the copies of each for all teams, are too close to a tile.
    crowding: Vec<u8>,
    /// Centrelines.
    roads: Vec<Vec<Point>>,
    new_roads: Vec<RoadEntry>,
}

impl Planner {
    fn new(layout: &MapLayout) -> Self {
        let (grid, _, _) = map_layout::build(layout);
        let size = layout.size as usize;
        let centre = size as f64 * 0.5;
        let turns = match layout.teams {
            2 => vec![[1.0, 0.0], [-1.0, 0.0]],
            4 => vec![[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]],
            n => (0..n)
                .map(|i| f64::from(i) * std::f64::consts::TAU / f64::from(n))
                .map(|a| [libm::cos(a), libm::sin(a)])
                .collect(),
        };
        let to_f64 = |p: &[f32; 2]| p.map(f64::from);
        let mut planner = Self {
            size,
            centre,
            turns,
            buildings: layout
                .buildings
                .iter()
                .map(|b| {
                    let (x, z) = b.footprint();
                    let half = [f64::from(x) * 0.5, f64::from(z) * 0.5];
                    (to_f64(&[b.x, b.z]), half)
                })
                .collect(),
            cells: (0..size * size)
                .map(|i| grid.cell_at((i % size) as u32, (i / size) as u32))
                .collect(),
            is_closed: vec![false; size * size],
            crowding: vec![0; size * size],
            roads: layout
                .roads
                .iter()
                .map(|r| r.points.iter().map(to_f64).collect())
                .collect(),
            new_roads: Vec::new(),
        };
        let bases: Vec<Point> = layout.bases.iter().map(to_f64).collect();
        planner.close_tiles(&bases);
        for i in 0..planner.buildings.len() {
            planner.crowd(i, true);
        }
        planner
    }

    fn position(&self, building: usize) -> Point {
        self.buildings[building].0
    }

    /// `p` turned around the middle of the map.
    fn turned(&self, p: Point, [cos, sin]: Point) -> Point {
        let (x, z) = (p[0] - self.centre, p[1] - self.centre);
        [
            self.centre + x * cos - z * sin,
            self.centre + x * sin + z * cos,
        ]
    }

    fn tile_at(&self, p: Point) -> Option<usize> {
        let end = self.size as f64;
        let is_inside = p.iter().all(|&c| c >= 0.0 && c < end);
        is_inside.then(|| p[1] as usize * self.size + p[0] as usize)
    }

    fn middle_of(&self, tile: usize) -> Point {
        [
            (tile % self.size) as f64 + 0.5,
            (tile / self.size) as f64 + 0.5,
        ]
    }

    fn close_tiles(&mut self, bases: &[Point]) {
        let reach = WIDTH * 0.5 + SHORE;
        let r = reach.ceil() as isize;
        let size = self.size as isize;
        for tile in 0..self.cells.len() {
            let p = self.middle_of(tile);
            let is_near_edge = p.iter().any(|&c| c < 4.0 || c > self.size as f64 - 4.0);
            if is_near_edge || bases.iter().any(|&b| distance(b, p) < BASE_RADIUS) {
                self.is_closed[tile] = true;
            }
            let is_barrier = matches!(
                self.cells[tile],
                TerrainCell::Water | TerrainCell::Cliff | TerrainCell::Bridge
            );
            if !is_barrier {
                continue;
            }
            let (x, z) = (tile as isize % size, tile as isize / size);
            for (dz, dx) in (-r..=r).flat_map(|dz| (-r..=r).map(move |dx| (dz, dx))) {
                let is_in_reach = ((dx * dx + dz * dz) as f64) <= reach * reach;
                let (x, z) = (x + dx, z + dz);
                if is_in_reach && (0..size).contains(&x) && (0..size).contains(&z) {
                    self.is_closed[(z * size + x) as usize] = true;
                }
            }
        }
    }

    /// Adds or removes the space that building `i` needs, for every team: the models of its copies
    /// have other sizes.
    fn crowd(&mut self, i: usize, is_added: bool) {
        let (p, half) = self.buildings[i];
        let reach = WIDTH * 0.5 + VERGE;
        for turn in self.turns.clone() {
            let [cos, sin] = turn.map(f64::abs);
            let [x, z] = self.turned(p, turn);
            let half_x = half[0] * cos + half[1] * sin + reach;
            let half_z = half[0] * sin + half[1] * cos + reach;
            let last = self.size - 1;
            let tiles =
                |from: f64, to: f64| (from.max(0.0) as usize)..=(to.max(0.0) as usize).min(last);
            for tz in tiles(z - half_z, z + half_z) {
                for tx in tiles(x - half_x, x + half_x) {
                    let count = &mut self.crowding[tz * self.size + tx];
                    *count = if is_added { *count + 1 } else { *count - 1 };
                }
            }
        }
    }

    /// Building `i` and its counterparts for the other teams.
    fn copies_of(&self, i: usize) -> Vec<usize> {
        let mut copies = vec![i];
        for &turn in &self.turns[1..] {
            let p = self.turned(self.position(i), turn);
            // Three teams don't fit the grid exactly
            let copy = (0..self.buildings.len()).find(|&o| distance(self.position(o), p) < 1.5);
            copies.extend(copy);
        }
        copies
    }

    /// The nearest point on a centreline, and the distance to it.
    fn nearest_road(&self, p: Point) -> (f64, Point) {
        let mut best = (f64::MAX, p);
        for s in self.roads.iter().flat_map(|r| r.windows(2)) {
            let q = nearest_on_segment(p, s[0], s[1]);
            let d = distance(p, q);
            if d < best.0 {
                best = (d, q);
            }
        }
        best
    }

    /// The cost of a road over `tile`, or `None` if there can be none.
    fn cost(&self, tile: usize) -> Option<u32> {
        if self.is_closed[tile] || self.crowding[tile] > 0 {
            return None;
        }
        Some(match self.cells[tile] {
            TerrainCell::Crops => CROPS,
            TerrainCell::Forest => FOREST,
            _ => OPEN,
        })
    }

    /// The way from `building` to the nearest road, or `None` if it has one or cannot get one.
    fn plan(&mut self, building: usize, copies: &[usize]) -> Option<Vec<Point>> {
        // It doesn't stand in its own way
        for &i in copies {
            self.crowd(i, false);
        }
        let route = self.find_route(building);
        for &i in copies {
            self.crowd(i, true);
        }
        let mut route = route?;
        let goal = *route.last()?;
        // Start in front of the walls
        let first = route.iter().position(|&t| self.crowding[t] == 0)?;
        route.drain(..first);
        if route.len() < 2 {
            return None;
        }
        let points: Vec<Point> = route.iter().map(|&t| self.middle_of(t)).collect();
        let mut points = self.straighten(&points);
        points.push(self.nearest_road(self.middle_of(goal)).1);
        let rounded = round_corners(&points);
        let is_free = rounded.windows(2).all(|s| self.is_open_between(s[0], s[1]));
        Some(if is_free { rounded } else { points })
    }

    /// The tiles of the cheapest way from the middle of `building` to a road.
    fn find_route(&self, building: usize) -> Option<Vec<usize>> {
        let start = self.tile_at(self.position(building))?;
        let mut costs = vec![u32::MAX; self.cells.len()];
        let mut from = vec![start; self.cells.len()];
        let mut open = BinaryHeap::from([Reverse((0, start))]);
        costs[start] = 0;
        while let Some(Reverse((cost, tile))) = open.pop() {
            if cost > costs[tile] {
                continue;
            }
            if self.cells[tile] == TerrainCell::Road {
                let mut route = vec![tile];
                let mut at = tile;
                while at != start {
                    at = from[at];
                    route.push(at);
                }
                route.reverse();
                return Some(route);
            }
            let (x, z) = (tile % self.size, tile / self.size);
            // Closed tiles near the edge of the map keep this in range
            for (dx, dz) in [
                (1, 0),
                (0, 1),
                (-1, 0),
                (0, -1),
                (1, 1),
                (-1, 1),
                (-1, -1),
                (1, -1),
            ] {
                let (nx, nz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if nx >= self.size || nz >= self.size {
                    continue;
                }
                let next = nz * self.size + nx;
                let Some(step) = self.cost(next) else {
                    continue;
                };
                let step = if dx != 0 && dz != 0 {
                    step * 14 / 10
                } else {
                    step
                };
                let total = cost + step;
                if total < costs[next] && total <= MAX_COST {
                    costs[next] = total;
                    from[next] = tile;
                    open.push(Reverse((total, next)));
                }
            }
        }
        None
    }

    /// Leaves out the points between which there is a straight way.
    fn straighten(&self, points: &[Point]) -> Vec<Point> {
        let mut kept = vec![points[0]];
        let mut at = 0;
        while at + 1 < points.len() {
            let next = (at + 1..points.len())
                .rev()
                .find(|&i| i == at + 1 || self.is_open_between(points[at], points[i]))
                .unwrap_or(at + 1);
            kept.push(points[next]);
            at = next;
        }
        kept
    }

    fn is_open_between(&self, a: Point, b: Point) -> bool {
        let steps = (distance(a, b) * 4.0).ceil().max(1.0);
        (0..=steps as u32).all(|i| {
            let p = lerp(a, b, f64::from(i) / steps);
            self.tile_at(p)
                .is_some_and(|t| self.cells[t] == TerrainCell::Road || self.cost(t).is_some())
        })
    }

    /// Marks the tiles of a road, so that later ones can join it.
    fn pave(&mut self, points: &[Point]) {
        let size = self.size;
        for s in points.windows(2) {
            let tiles = |axis: usize| {
                let (from, to) = (s[0][axis].min(s[1][axis]), s[0][axis].max(s[1][axis]));
                (from - WIDTH).max(0.0) as usize..((to + WIDTH) as usize).min(size)
            };
            for tile in tiles(1).flat_map(|z| tiles(0).map(move |x| z * size + x)) {
                let p = self.middle_of(tile);
                if distance(p, nearest_on_segment(p, s[0], s[1])) <= WIDTH * 0.5 {
                    self.cells[tile] = TerrainCell::Road;
                }
            }
        }
    }

    /// Builds a road for every team.
    fn add(&mut self, road: &[Point]) {
        for turn in self.turns.clone() {
            let points: Vec<Point> = road
                .iter()
                .map(|&p| {
                    let offset = self.turned(p, turn).map(|c| c - self.centre);
                    offset.map(|d| self.centre + (d / SNAP).round() * SNAP)
                })
                .collect();
            self.pave(&points);
            self.new_roads.push(RoadEntry {
                kind: RoadKind::DirtTrack,
                width: WIDTH as f32,
                points: points.iter().map(|p| p.map(|c| c as f32)).collect(),
            });
            self.roads.push(points);
        }
    }
}

/// Cuts the corners of a line twice, and keeps its ends.
fn round_corners(points: &[Point]) -> Vec<Point> {
    let mut points = points.to_vec();
    for _ in 0..2 {
        let mut cut = vec![points[0]];
        for (i, s) in points.windows(2).enumerate() {
            if i > 0 {
                cut.push(lerp(s[0], s[1], 0.25));
            }
            if i + 2 < points.len() {
                cut.push(lerp(s[0], s[1], 0.75));
            }
        }
        cut.push(points[points.len() - 1]);
        points = cut;
    }
    points
}

fn distance(a: Point, b: Point) -> f64 {
    let (x, z) = (a[0] - b[0], a[1] - b[1]);
    (x * x + z * z).sqrt()
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn nearest_on_segment(p: Point, a: Point, b: Point) -> Point {
    let (x, z) = (b[0] - a[0], b[1] - a[1]);
    let length_sq = (x * x + z * z).max(1e-9);
    let t = ((p[0] - a[0]) * x + (p[1] - a[1]) * z) / length_sq;
    lerp(a, b, t.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_layout::layout_for_seed;
    use crate::types::MapId;

    /// Distance between the edge of the nearest road and the walls of building `i`.
    fn road_gap(layout: &MapLayout, i: usize) -> f64 {
        let b = &layout.buildings[i];
        let (x, z) = b.footprint();
        let half = [f64::from(x) * 0.5, f64::from(z) * 0.5];
        let mut best = f64::MAX;
        for road in &layout.roads {
            for s in road.points.windows(2) {
                let (from, to) = (s[0].map(f64::from), s[1].map(f64::from));
                let steps = (distance(from, to) * 4.0).ceil().max(1.0);
                for step in 0..=steps as u32 {
                    let p = lerp(from, to, f64::from(step) / steps);
                    let dx = ((p[0] - f64::from(b.x)).abs() - half[0]).max(0.0);
                    let dz = ((p[1] - f64::from(b.z)).abs() - half[1]).max(0.0);
                    best = best.min((dx * dx + dz * dz).sqrt() - f64::from(road.width) * 0.5);
                }
            }
        }
        best
    }

    /// Copies for other teams can be larger than a building, so its road may end a little earlier.
    /// With three teams they also stand at an angle.
    fn is_joined(layout: &MapLayout, i: usize) -> bool {
        road_gap(layout, i) < if layout.teams == 3 { 6.0 } else { 5.0 }
    }

    #[test]
    fn roads_lead_to_farmsteads_and_landmarks() {
        let (mut major, mut joined) = (0, 0);
        for teams in [2, 3, 4] {
            for size in [192, 256, 320, 384] {
                for seed in [0, 81732] {
                    let name = format!("{teams} teams, {size}, seed {seed}");
                    let layout = layout_for_seed(MapId::Farmland, seed, teams, size).unwrap();
                    let (mut here, mut near) = (0, 0);
                    for i in 0..layout.buildings.len() {
                        let gap = road_gap(&layout, i);
                        assert!(gap > 0.4, "{name}: road through building {i}, {gap:.2}");
                        if is_major(&layout, i) {
                            here += 1;
                            near += usize::from(is_joined(&layout, i));
                        }
                    }
                    println!("{name}: {near} of {here}, {} roads", layout.roads.len());
                    major += here;
                    joined += near;
                }
            }
        }
        assert!(joined * 100 >= major * 95, "{joined} of {major}");
    }
}
