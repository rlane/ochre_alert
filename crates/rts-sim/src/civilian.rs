//! The models of civilian buildings: which exist, how much ground they cover, and which of them stand
//! where.
//!
//! A building's [`Look`] says which model it has and which way it stands. It decides the footprint and
//! the picture. Hit points and garrison slots depend on the [`BuildingKind`] alone.
//!
//! The models are drawn in `web/src/renderer/civilian`, whose tests compare that list with
//! [`DESIGNS`].

use serde::{Deserialize, Serialize};

use crate::map_layout::{self, BuildingEntry, MapLayout};
use crate::terrain::{footprint_tile_bounds, TerrainGrid};
use crate::types::BuildingKind::{
    self, CivilianBlock as Block, CivilianLarge as Large, CivilianSmall as Small,
    CivilianTower as Tower,
};
use crate::types::{MapId, TerrainCell};

/// A model of a civilian building.
#[derive(Debug, Clone, Copy)]
pub struct Design {
    pub id: &'static str,
    pub kind: BuildingKind,
    /// Tiles along x and z, unless it stands end-on.
    pub footprint: (u8, u8),
    /// Rare: see [`MAX_LANDMARKS`].
    pub is_landmark: bool,
}

const fn design(id: &'static str, kind: BuildingKind, x: u8, z: u8) -> Design {
    Design {
        id,
        kind,
        footprint: (x, z),
        is_landmark: false,
    }
}

const fn landmark(id: &'static str, kind: BuildingKind, x: u8, z: u8) -> Design {
    Design {
        is_landmark: true,
        ..design(id, kind, x, z)
    }
}

/// Every model. Maps refer to them by position, so only ever add to the end.
pub const DESIGNS: [Design; 80] = [
    design("alpine-log-cabin", Small, 3, 3),
    design("alpine-tall-chalet", Small, 3, 2),
    design("alpine-painted-house", Small, 3, 3),
    design("alpine-a-frame", Small, 3, 3),
    landmark("alpine-hay-barn", Small, 3, 3),
    design("alpine-crooked-farmhouse", Small, 4, 3),
    landmark("alpine-chapel", Small, 3, 2),
    landmark("alpine-ski-hire", Small, 4, 3),
    design("alpine-family-chalet", Large, 5, 4),
    design("alpine-long-farm", Large, 7, 3),
    design("alpine-gabled-row", Large, 6, 3),
    design("alpine-half-timbered", Large, 5, 4),
    design("alpine-stone-manor", Large, 5, 4),
    landmark("alpine-village-church", Large, 6, 3),
    landmark("alpine-fire-station", Large, 5, 4),
    landmark("alpine-cable-car", Large, 6, 4),
    design("alpine-stepped-flats", Block, 6, 6),
    design("alpine-courtyard-farm", Block, 6, 6),
    design("alpine-cross-gable", Block, 6, 5),
    design("alpine-arcade-houses", Block, 7, 5),
    design("alpine-ski-flats", Block, 7, 5),
    landmark("alpine-parish-church", Block, 7, 5),
    landmark("alpine-grand-hotel", Block, 7, 6),
    landmark("alpine-town-hall", Block, 6, 6),
    design("farmland-clapboard-farmhouse", Small, 3, 3),
    design("farmland-ranch-house", Small, 4, 3),
    design("farmland-foursquare", Small, 3, 3),
    design("farmland-saltbox", Small, 3, 3),
    design("farmland-mobile-home", Small, 4, 2),
    landmark("farmland-schoolhouse", Small, 3, 3),
    landmark("farmland-farm-stand", Small, 3, 3),
    landmark("farmland-wind-pump", Small, 3, 3),
    design("farmland-gambrel-barn", Large, 6, 4),
    design("farmland-victorian", Large, 5, 4),
    design("farmland-machine-shed", Large, 5, 4),
    design("farmland-stable", Large, 7, 3),
    design("farmland-storefronts", Large, 5, 4),
    landmark("farmland-gas-station", Large, 6, 4),
    landmark("farmland-diner", Large, 7, 3),
    landmark("farmland-church", Large, 6, 3),
    design("farmland-dairy", Block, 7, 6),
    design("farmland-grain-bins", Block, 6, 6),
    design("farmland-main-street", Block, 6, 6),
    design("farmland-garden-flats", Block, 7, 5),
    design("farmland-feed-mill", Block, 7, 5),
    landmark("farmland-grain-elevator", Block, 7, 4),
    landmark("farmland-courthouse", Block, 6, 6),
    landmark("farmland-motel", Block, 7, 6),
    design("desert-courtyard-house", Small, 3, 3),
    design("desert-terrace-house", Small, 3, 3),
    design("desert-vaulted-house", Small, 4, 3),
    design("desert-beehive-house", Small, 3, 3),
    design("desert-unfinished-house", Small, 3, 3),
    landmark("desert-corner-shop", Small, 3, 3),
    landmark("desert-shrine", Small, 3, 3),
    landmark("desert-wind-catcher", Small, 3, 3),
    design("desert-riad", Large, 5, 5),
    design("desert-walk-up", Large, 4, 4),
    design("desert-shophouses", Large, 6, 3),
    design("desert-merchant-house", Large, 5, 4),
    design("desert-villa", Large, 6, 4),
    landmark("desert-mosque", Large, 5, 4),
    landmark("desert-souk", Large, 7, 3),
    landmark("desert-supermarket", Large, 6, 4),
    design("desert-slab-flats", Block, 7, 5),
    design("desert-court-flats", Block, 6, 6),
    design("desert-terrace-flats", Block, 6, 6),
    design("desert-arcade-block", Block, 6, 6),
    design("desert-deco-flats", Block, 6, 6),
    landmark("desert-grand-mosque", Block, 7, 6),
    landmark("desert-resort-hotel", Block, 7, 6),
    landmark("desert-mall", Block, 7, 6),
    design("desert-twin-towers", Tower, 8, 8),
    design("desert-stepped-office", Tower, 8, 8),
    design("desert-round-tower", Tower, 7, 7),
    design("desert-slab-tower", Tower, 9, 6),
    design("desert-lattice-office", Tower, 7, 7),
    landmark("desert-sail-hotel", Tower, 8, 7),
    landmark("desert-palace-hotel", Tower, 8, 8),
    landmark("desert-broadcast-centre", Tower, 8, 7),
];

/// Which model a building has: 0 for the plain one of its kind, or else 1 + its position in
/// [`DESIGNS`], plus [`Look::END_ON`] if it stands a quarter turn round.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Look(pub u8);

impl Look {
    pub const PLAIN: Self = Self(0);
    pub const END_ON: u8 = 0x80;

    fn new(index: usize, end_on: bool) -> Self {
        Self(index as u8 + 1 + if end_on { Self::END_ON } else { 0 })
    }

    pub fn is_plain(&self) -> bool {
        *self == Self::PLAIN
    }

    fn index(self) -> Option<usize> {
        usize::from(self.0 & !Self::END_ON).checked_sub(1)
    }

    pub fn design(self) -> Option<&'static Design> {
        DESIGNS.get(self.index()?)
    }

    /// Whether a building of `kind` can look like this.
    pub fn suits(self, kind: BuildingKind) -> bool {
        self.is_plain() || self.design().is_some_and(|d| d.kind == kind)
    }

    /// Tiles that a building of `kind` covers along x and z.
    pub fn footprint(self, kind: BuildingKind) -> (u8, u8) {
        match self.design() {
            Some(d) if self.0 & Self::END_ON != 0 => (d.footprint.1, d.footprint.0),
            Some(d) => d.footprint,
            None => kind.footprint(),
        }
    }
}

/// Most landmarks on one map.
pub const MAX_LANDMARKS: usize = 9;
/// One building in this many may be a landmark.
const BUILDINGS_PER_LANDMARK: usize = 8;
/// Buildings of the same model stand at least this many tiles apart, if there is another choice.
const SAME_MODEL_DISTANCE: f32 = 26.0;
/// Tiles between two buildings that Tanks pass with ease. They need 2.8, but may get stuck in a lane
/// that is hardly wider.
const OPEN_LANE: f32 = 3.5;
/// Between two buildings that are closer than this, a Tank does not fit at all.
const CLOSED_LANE: f32 = 2.5;
/// The least that infantry need.
const FOOTPATH: f32 = 1.5;
/// Free tiles around a model that is larger than the plain one of its kind, so that it touches no road, tree, water or slope.
const MARGIN: i32 = 1;
/// How many large buildings of each team may become blocks, on maps whose recipe has no blocks.
const BLOCKS_PER_TEAM: usize = 2;

#[allow(clippy::single_range_in_vec_init)]
fn designs_of(map: MapId) -> &'static [std::ops::Range<usize>] {
    match map {
        MapId::AlpineVillage | MapId::Timberline => &[0..24],
        MapId::Farmland | MapId::HighRimBasin | MapId::GreatLake => &[24..48],
        MapId::UrbanDesert | MapId::RedRockMesa | MapId::PacificAtoll => &[48..80],
        MapId::IndustrialCanals => &[
            26..30,
            34..35,
            36..39,
            42..45,
            46..48,
            52..54,
            57..59,
            63..69,
            71..77,
            79..80,
        ],
    }
}

fn design_indices(map: MapId) -> impl Iterator<Item = usize> + Clone {
    designs_of(map).iter().cloned().flatten()
}

#[cfg(test)]
fn has_design(map: MapId, idx: usize) -> bool {
    designs_of(map).iter().any(|r| r.contains(&idx))
}

/// Gives every civilian building of `layout` a model, and turns a few large buildings of villages and
/// farms into blocks. Positions stay as they are, and every building still stands where the engine
/// allows it: each kind has models of the same size as the plain one.
pub fn dress(layout: &mut MapLayout) {
    let (grid, _, _) = map_layout::build(layout);
    let mut rng =
        Rng(layout.seed ^ (u64::from(layout.teams) << 40) ^ (u64::from(layout.size) << 48));
    if matches!(layout.map, MapId::AlpineVillage | MapId::Farmland) {
        promote_to_blocks(layout, &grid, &mut rng);
    }

    let mut order: Vec<usize> = (0..layout.buildings.len())
        .filter(|&i| layout.buildings[i].kind.is_civilian())
        .collect();
    rng.shuffle(&mut order);
    let mut uses = [0usize; DESIGNS.len()];

    // Landmarks first, while there is most room. Each stands on a map only once
    let mut landmarks: Vec<usize> = design_indices(layout.map)
        .filter(|&d| DESIGNS[d].is_landmark)
        .collect();
    rng.shuffle(&mut landmarks);
    let most = (order.len() / BUILDINGS_PER_LANDMARK).clamp(1, MAX_LANDMARKS);
    for d in landmarks {
        if uses.iter().sum::<usize>() == most {
            break;
        }
        let end_on = rng.below(2) == 1;
        let mut free = order
            .iter()
            .copied()
            .filter(|&i| layout.buildings[i].look.is_plain());
        let site = free.find_map(|i| {
            [end_on, !end_on]
                .map(|end_on| Look::new(d, end_on))
                .into_iter()
                .find(|&look| fits(layout, &grid, i, look))
                .map(|look| (i, look))
        });
        if let Some((i, look)) = site {
            layout.buildings[i].look = look;
            uses[d] += 1;
        }
    }

    for i in order {
        if !layout.buildings[i].look.is_plain() {
            continue;
        }
        // Two buildings that nearly touch get their models together. One alone could only have the plain
        // size, as any other would leave a gap in which Tanks get stuck
        let neighbour = (0..layout.buildings.len()).find(|&o| {
            let (b, other) = (&layout.buildings[i], &layout.buildings[o]);
            o != i
                && other.kind.is_civilian()
                && other.look.is_plain()
                && gap(b, b.footprint(), other) < CLOSED_LANE
        });
        let mine = choices(layout, i, &uses, &mut rng);
        if let Some(o) = neighbour {
            let others = choices(layout, o, &uses, &mut rng);
            let mut pairs: Vec<(Choice, Choice)> = mine
                .iter()
                .flat_map(|&a| others.iter().map(move |&b| (a, b)))
                .filter(|(a, b)| a.look.index() != b.look.index())
                .collect();
            pairs.sort_by_key(|(a, b)| {
                (
                    u8::from(a.is_near) + u8::from(b.is_near),
                    a.uses + b.uses,
                    a.dice ^ b.dice,
                )
            });
            let both = pairs
                .iter()
                .find(|(a, b)| pair_fits(layout, &grid, (i, a.look), (o, b.look)));
            if let Some((a, b)) = both {
                for (i, look) in [(i, a.look), (o, b.look)] {
                    layout.buildings[i].look = look;
                    uses[look.index().unwrap_or(0)] += 1;
                }
                continue;
            }
        }
        if let Some(c) = mine.iter().find(|c| fits(layout, &grid, i, c.look)) {
            layout.buildings[i].look = c.look;
            uses[c.look.index().unwrap_or(0)] += 1;
        }
    }
}

/// A model that a building could have.
#[derive(Clone, Copy)]
struct Choice {
    /// Whether another building close by has the same.
    is_near: bool,
    uses: usize,
    dice: u64,
    look: Look,
}

/// All models for building `i` that are not landmarks, the best first.
fn choices(
    layout: &MapLayout,
    i: usize,
    uses: &[usize; DESIGNS.len()],
    rng: &mut Rng,
) -> Vec<Choice> {
    let b = layout.buildings[i];
    let mut found = Vec::new();
    for d in design_indices(layout.map) {
        if DESIGNS[d].is_landmark || DESIGNS[d].kind != b.kind {
            continue;
        }
        let is_near = layout.buildings.iter().any(|o| {
            o.look.index() == Some(d)
                && (o.x - b.x).powi(2) + (o.z - b.z).powi(2) < SAME_MODEL_DISTANCE.powi(2)
        });
        for end_on in [false, true] {
            found.push(Choice {
                is_near,
                uses: uses[d],
                dice: rng.next(),
                look: Look::new(d, end_on),
            });
        }
    }
    found.sort_by_key(|c| (c.is_near, c.uses, c.dice));
    found
}

/// Makes a block of a large building and of its copies for the other teams.
fn promote_to_blocks(layout: &mut MapLayout, grid: &TerrainGrid, rng: &mut Rng) {
    let mut order: Vec<usize> = (0..layout.buildings.len())
        .filter(|&i| layout.buildings[i].kind == Large)
        .collect();
    // Leave most of the large buildings as they are
    let most = (order.len() / usize::from(layout.teams) / 2).min(BLOCKS_PER_TEAM);
    rng.shuffle(&mut order);
    let mut made = 0;
    for i in order {
        if made == most {
            break;
        }
        if layout.buildings[i].kind != Large {
            continue;
        }
        let Some(copies) = copies_of(layout, i) else {
            continue;
        };
        let before = layout.buildings.clone();
        let all_fit = copies.into_iter().all(|c| {
            let fits = fits_as(layout, grid, c, Block.footprint(), None);
            layout.buildings[c].kind = Block;
            fits
        });
        if all_fit {
            made += 1;
        } else {
            layout.buildings = before;
        }
    }
}

/// The building `i` and its counterpart for each other team, or `None` if a team has none.
fn copies_of(layout: &MapLayout, i: usize) -> Option<Vec<usize>> {
    let b = layout.buildings[i];
    let centre = layout.size as f32 * 0.5;
    let (x, z) = (b.x - centre, b.z - centre);
    (0..layout.teams)
        .map(|team| {
            let turn = f64::from(team) * std::f64::consts::TAU / f64::from(layout.teams);
            let (cos, sin) = (libm::cos(turn) as f32, libm::sin(turn) as f32);
            let at = (centre + x * cos - z * sin, centre + x * sin + z * cos);
            layout.buildings.iter().position(|o| {
                o.kind == b.kind && (o.x - at.0).abs() < 0.6 && (o.z - at.1).abs() < 0.6
            })
        })
        .collect()
}

fn fits(layout: &MapLayout, grid: &TerrainGrid, i: usize, look: Look) -> bool {
    let b = layout.buildings[i];
    look.suits(b.kind) && fits_as(layout, grid, i, look.footprint(b.kind), None)
}

/// Whether two plain buildings could change at the same time.
fn pair_fits(layout: &MapLayout, grid: &TerrainGrid, a: (usize, Look), b: (usize, Look)) -> bool {
    let (now_a, now_b) = (layout.buildings[a.0], layout.buildings[b.0]);
    let (size_a, size_b) = (a.1.footprint(now_a.kind), b.1.footprint(now_b.kind));
    let new_b = BuildingEntry { look: b.1, ..now_b };
    keeps_lane(
        gap(&now_a, now_a.footprint(), &now_b),
        gap(&now_a, size_a, &new_b),
    ) && fits_as(layout, grid, a.0, size_a, Some(b.0))
        && fits_as(layout, grid, b.0, size_b, Some(a.0))
}

/// Whether building `i` could cover `new` tiles instead of those it covers now, as far as all others
/// but `except` are concerned.
fn fits_as(
    layout: &MapLayout,
    grid: &TerrainGrid,
    i: usize,
    new: (u8, u8),
    except: Option<usize>,
) -> bool {
    let b = layout.buildings[i];
    let now = b.footprint();
    let is_within = new.0 <= now.0 && new.1 <= now.1;
    if !is_within && !(grid.can_place_footprint(b.x, b.z, new) && has_margin(grid, &b, new)) {
        return false;
    }
    layout.buildings.iter().enumerate().all(|(o, other)| {
        let far = (other.x - b.x).abs().max((other.z - b.z).abs()) > 16.0;
        o == i || except == Some(o) || far || keeps_lane(gap(&b, now, other), gap(&b, new, other))
    })
}

fn has_margin(grid: &TerrainGrid, b: &BuildingEntry, size: (u8, u8)) -> bool {
    let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(b.x, b.z, size.0, size.1);
    (min_z - MARGIN..=max_z + MARGIN).all(|z| {
        (min_x - MARGIN..=max_x + MARGIN).all(|x| {
            grid.in_bounds(x, z)
                && matches!(
                    grid.cell_at(x as u32, z as u32),
                    TerrainCell::Open | TerrainCell::Crops
                )
        })
    })
}

/// Whether a lane may change its width like this: an open one stays open, and one that is closed to
/// Tanks does not become one in which they get stuck.
fn keeps_lane(now: f32, new: f32) -> bool {
    new >= OPEN_LANE
        || new == now
        || (now < OPEN_LANE && new >= now && now >= CLOSED_LANE)
        || (now < CLOSED_LANE && new < CLOSED_LANE && new >= now.min(FOOTPATH))
}

/// Tiles between the walls of `a`, if it covered `size`, and of `b`, also from corner to corner.
fn gap(a: &BuildingEntry, size: (u8, u8), b: &BuildingEntry) -> f32 {
    let other = b.footprint();
    let along = |d: f32, p: u8, q: u8| (d.abs() - f32::from(p + q) * 0.5).max(0.0);
    let x = along(a.x - b.x, size.0, other.0);
    let z = along(a.z - b.z, size.1, other.1);
    (x * x + z * z).sqrt()
}

/// SplitMix64, which gives the same numbers on every platform.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_layout::standard_layout;
    use crate::types::MAX_BUILDING_HALF_EXTENT;

    fn standard_layouts() -> impl Iterator<Item = MapLayout> {
        let maps = MapId::ALL;
        maps.into_iter()
            .flat_map(|map| [2, 3, 4].map(|teams| (map, teams)))
            .flat_map(|(map, teams)| {
                [192, 256, 320, 384].map(|size| standard_layout(map, teams, size).unwrap())
            })
    }

    #[test]
    fn every_kind_has_models_of_the_plain_size() {
        for map in MapId::ALL {
            let has_towers = design_indices(map).any(|d| DESIGNS[d].kind == Tower);
            for kind in [Small, Large, Block, Tower] {
                let of_kind = || design_indices(map).filter(|&d| DESIGNS[d].kind == kind);
                if of_kind().count() == 0 {
                    assert_eq!((kind, !has_towers), (Tower, true));
                    continue;
                }
                assert!(of_kind()
                    .any(|d| !DESIGNS[d].is_landmark && DESIGNS[d].footprint == kind.footprint()));
            }
        }
        for d in &DESIGNS {
            let widest = f32::from(d.footprint.0.max(d.footprint.1));
            assert!(widest * 0.5 <= MAX_BUILDING_HALF_EXTENT, "{}", d.id);
        }
    }

    #[test]
    fn every_building_of_a_standard_layout_gets_a_model() {
        for layout in standard_layouts() {
            let name = format!("{:?}/{}/{}", layout.map, layout.teams, layout.size);
            let civilians: Vec<&BuildingEntry> = layout
                .buildings
                .iter()
                .filter(|b| b.kind.is_civilian())
                .collect();
            let mut uses = [0usize; DESIGNS.len()];
            for b in &civilians {
                assert!(!b.look.is_plain() && b.look.suits(b.kind), "{name}: {b:?}");
                let index = b.look.index().unwrap();
                assert!(has_design(layout.map, index), "{name}: {b:?}");
                uses[index] += 1;
            }
            let landmarks = || (0..DESIGNS.len()).filter(|&d| DESIGNS[d].is_landmark);
            assert!(landmarks().all(|d| uses[d] <= 1), "{name}");
            let count = landmarks().map(|d| uses[d]).sum::<usize>();
            let blocks = civilians.iter().filter(|b| b.kind == Block).count();
            println!(
                "{name}: {} buildings, {} models, {count} landmarks, {blocks} blocks, most used {}",
                civilians.len(),
                uses.iter().filter(|&&n| n > 0).count(),
                uses.iter().max().unwrap(),
            );
            let most = (civilians.len() / BUILDINGS_PER_LANDMARK).clamp(1, MAX_LANDMARKS);
            assert!((1..=most).contains(&count), "{name}: {count}");
            let sizes = civilians
                .iter()
                .filter(|b| b.footprint() != b.kind.footprint());
            assert!(sizes.count() > 0, "{name}: all the same size");
        }
    }

    #[test]
    fn models_survive_encoding_and_old_layouts_have_none() {
        let layout = standard_layout(MapId::UrbanDesert, 2, 256).unwrap();
        assert_eq!(MapLayout::decode(&layout.encode()).unwrap(), layout);
        let old: BuildingEntry = serde_json::from_str(r#"["CivilianSmall",1.5,2.5]"#).unwrap();
        assert_eq!(old, BuildingEntry::new(Small, 1.5, 2.5));
        let json = serde_json::to_string(&old).unwrap();
        assert_eq!(json, r#"["CivilianSmall",1.5,2.5]"#);
        // A tower's model on a house
        let mut wrong = layout.clone();
        let house = wrong.buildings.iter_mut().find(|b| b.kind == Small);
        house.unwrap().look = Look(80);
        assert!(MapLayout::decode(&wrong.encode()).is_err());
    }
}
