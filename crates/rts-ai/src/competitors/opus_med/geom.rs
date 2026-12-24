//! Map geometry and small observation queries shared by every module.

use rts_sim::types::{BuildingKind, UnitKind};

use crate::observe::{BotObservation, ObservedBuilding, ObservedScrap, ObservedUnit};

/// Anything with a map position, so distances read `d2(unit, building)`.
pub trait Pos {
    fn pos(&self) -> (f32, f32);
}

impl Pos for (f32, f32) {
    fn pos(&self) -> (f32, f32) {
        *self
    }
}

impl<T: Pos> Pos for &T {
    fn pos(&self) -> (f32, f32) {
        (**self).pos()
    }
}

macro_rules! impl_pos {
    ($($t:ty),*) => { $(impl Pos for $t {
        fn pos(&self) -> (f32, f32) {
            (self.x, self.z)
        }
    })* };
}
impl_pos!(ObservedUnit, ObservedBuilding, ObservedScrap, super::memory::SeenEnemy);

/// Squared distance.
#[inline]
pub fn d2(a: impl Pos, b: impl Pos) -> f32 {
    let ((ax, az), (bx, bz)) = (a.pos(), b.pos());
    let (dx, dz) = (ax - bx, az - bz);
    dx * dx + dz * dz
}

pub fn dist(a: impl Pos, b: impl Pos) -> f32 {
    d2(a, b).sqrt()
}

/// Strictly closer than `r`.
#[inline]
pub fn within(a: impl Pos, b: impl Pos, r: f32) -> bool {
    d2(a, b) < r * r
}

/// Item with the lowest score (the first one on ties).
pub fn best<T>(items: impl Iterator<Item = T>, score: impl Fn(&T) -> f32) -> Option<T> {
    items.min_by(|a, b| score(a).total_cmp(&score(b)))
}

pub fn nearest<T: Pos>(items: impl Iterator<Item = T>, to: impl Pos) -> Option<T> {
    let to = to.pos();
    best(items, |i| d2(i, to))
}

/// Mean position, or `None` when there are no items.
pub fn centroid<T: Pos>(items: impl Iterator<Item = T>) -> Option<(f32, f32)> {
    let (mut x, mut z, mut n) = (0.0_f32, 0.0_f32, 0.0_f32);
    for i in items {
        let p = i.pos();
        x += p.0;
        z += p.1;
        n += 1.0;
    }
    (n > 0.0).then(|| (x / n, z / n))
}

/// `from` moved by `len` in the direction (`dx`, `dz`), which has length `d`.
pub fn along(from: (f32, f32), (dx, dz): (f32, f32), d: f32, len: f32) -> (f32, f32) {
    (from.0 + (dx / d) * len, from.1 + (dz / d) * len)
}

/// Keeps a point at least `m` tiles inside the map.
pub fn clamp_map(obs: &BotObservation<'_>, p: (f32, f32), m: f32) -> (f32, f32) {
    (p.0.clamp(m, obs.map_width as f32 - m), p.1.clamp(m, obs.map_height as f32 - m))
}

pub fn passable(obs: &BotObservation<'_>, kind: UnitKind, p: (f32, f32), r: i32) -> (f32, f32) {
    obs.find_nearest_fair_passable(kind, p.0, p.1, r)
}

/// Enemy spawn estimate: 2-team maps are point-symmetric (public map knowledge, not scouting).
pub fn mirrored_home(obs: &BotObservation<'_>, home: (f32, f32)) -> (f32, f32) {
    clamp_map(obs, (obs.map_width as f32 - home.0, obs.map_height as f32 - home.1), 8.0)
}

/// Rough combat-power weight of a unit kind (Infantry = 1.0).
#[inline]
pub fn unit_power(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::Engineer => 0.0,
        UnitKind::Infantry => 1.0,
        UnitKind::Tank => 4.2,
        UnitKind::Helicopter => 4.0,
    }
}

pub fn power_sum<'a>(units: impl Iterator<Item = &'a ObservedUnit>) -> f32 {
    units.map(|u| unit_power(u.kind)).sum()
}

/// Our own and our teammates' units.
pub fn friends<'a>(obs: &'a BotObservation<'_>) -> impl Iterator<Item = &'a ObservedUnit> {
    obs.my_units.iter().chain(obs.ally_units.iter())
}

pub fn of_kind(units: &[ObservedUnit], kind: UnitKind) -> impl Iterator<Item = &ObservedUnit> {
    units.iter().filter(move |u| u.kind == kind)
}

/// Visible enemies that can fight (everything but Engineers).
pub fn enemy_fighters<'a>(obs: &'a BotObservation<'_>) -> impl Iterator<Item = &'a ObservedUnit> {
    obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer)
}

pub fn production(buildings: &[ObservedBuilding]) -> impl Iterator<Item = &ObservedBuilding> {
    buildings.iter().filter(|b| b.kind.is_production())
}

pub fn has_complete(obs: &BotObservation<'_>, kind: BuildingKind) -> bool {
    obs.my_buildings.iter().any(|b| b.kind == kind && b.is_complete())
}

pub fn has_team(obs: &BotObservation<'_>) -> bool {
    !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty()
}

pub fn hp_frac(b: &ObservedBuilding) -> f32 {
    b.hp / b.max_hp.max(1.0)
}

/// Mean position of the units listed in `ids`.
pub fn group_centroid(units: &[ObservedUnit], ids: &[u32], fallback: (f32, f32)) -> (f32, f32) {
    centroid(units.iter().filter(|u| ids.contains(&u.id))).unwrap_or(fallback)
}

/// Per-player standoff point on a firing arc around `at`, so allied units never stack inside splash
/// radii or block each other's fire. `flank_wings` (Infantry) picks the outer flanks and leaves
/// the centre corridor to the Tanks.
pub fn siege_arc_point(
    obs: &BotObservation<'_>,
    at: impl Pos,
    home: (f32, f32),
    standoff: f32,
    flank_wings: bool,
) -> (f32, f32) {
    let at = at.pos();
    let base_ang = (home.1 - at.1).atan2(home.0 - at.0);
    let offset = if flank_wings {
        let side = if obs.player_id.is_multiple_of(2) { 1.0 } else { -1.0 };
        side * (1.15 + ((obs.player_id as usize / 2) % 4) as f32 * 0.24)
    } else {
        (((obs.player_id as usize) % 7) as f32 - 3.0) * 0.34
    };
    let spot = |ang: f32| clamp_map(obs, (at.0 + ang.cos() * standoff, at.1 + ang.sin() * standoff), 6.0);
    // Primary arc angle, mirrored angle (for buildings at the map edge), then straight on.
    let p = [base_ang + offset, base_ang - offset]
        .into_iter()
        .map(spot)
        .find(|p| d2(*p, at) >= (standoff * 0.72).powi(2))
        .unwrap_or_else(|| spot(base_ang));
    passable(obs, UnitKind::Tank, p, 8)
}

/// Enemy production building within `r` tiles of `u` that friendly armor or air is shelling.
pub fn blast_zone<'a>(
    obs: &'a BotObservation<'_>,
    u: &ObservedUnit,
    r: f32,
) -> Option<&'a ObservedBuilding> {
    let shells = |a: &ObservedUnit, b: &ObservedBuilding| {
        a.id != u.id && matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter) && within(a, b, 28.0)
    };
    production(&obs.enemy_buildings).find(|b| within(u, *b, r) && friends(obs).any(|a| shells(a, b)))
}
