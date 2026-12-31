//! What a player may know about a building.
//!
//! [`World::building_view`] describes a building as its owner sees it, and
//! [`BuildingView::as_seen_by_enemy`] removes what opponents must not learn. Single player (the
//! render snapshots) and multiplayer (the delta encoder in `rts-proto`) both use these.

use crate::sim::{LastSeenCivState, World};
use crate::types::{
    BuildingKind, BLDG_FLAG_CAPTURING, BLDG_FLAG_PRODUCING, BLDG_FLAG_RELOADING_HELI,
    BLDG_FLAG_REPAIRING_UNIT, BLDG_FLAG_RUINED, BLDG_FLAG_UNDER_CONSTRUCTION, NEUTRAL_ID,
};

/// The state of a building that can change, apart from its health.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildingView {
    pub kind: BuildingKind,
    /// For civilian buildings, whoever garrisons it.
    pub team: u8,
    pub owner: u8,
    /// Construction, or else service of the docked unit, or capture of an oil derrick (`0..=1`).
    pub progress: f32,
    /// - Production buildings: progress of the unit in production (`255` = done)
    /// - Civilian buildings: size of the garrison
    /// - Oil derricks: the team that is capturing it, or `NEUTRAL_ID`
    pub detail: u8,
    pub flags: u16,
}

/// How well a player who does not own a building knows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BuildingSight {
    /// The player sees it now.
    Live,
    /// The player only remembers it, with the garrison it had when last seen, if ever.
    Remembered(Option<LastSeenCivState>),
}

impl World {
    /// Building `i` as its owner sees it.
    pub fn building_view(&self, i: usize) -> BuildingView {
        let b = &self.buildings;
        let view = BuildingView {
            kind: BuildingKind::from_u8(b.kind[i]).unwrap_or(BuildingKind::Barracks),
            team: b.team[i],
            owner: b.owner[i],
            progress: b.build_progress[i],
            detail: 0,
            flags: b.flags[i],
        };
        if view.kind.is_oil_derrick() {
            self.derrick_view(i, view)
        } else if view.kind.is_bridge() {
            BuildingView {
                team: NEUTRAL_ID,
                owner: NEUTRAL_ID,
                progress: (b.hp[i] / b.max_hp[i].max(1.0)).clamp(0.0, 1.0),
                detail: 0,
                ..view
            }
        } else if view.kind.is_production() {
            self.production_building_view(i, view)
        } else {
            let (garrison, occupant) = match b.garrison_count[i] {
                0 => (0, (NEUTRAL_ID, NEUTRAL_ID)),
                n => (
                    n,
                    self.building_garrison_occupant(i)
                        .unwrap_or((view.team, view.owner)),
                ),
            };
            BuildingView {
                team: occupant.0,
                owner: occupant.1,
                detail: garrison,
                ..view
            }
        }
    }

    /// Building `i` as `viewer_team` sees or remembers it. `NEUTRAL_ID` sees everything.
    pub fn building_view_for(&self, i: usize, viewer_team: u8) -> BuildingView {
        let view = self.building_view(i);
        if viewer_team == NEUTRAL_ID || view.team == viewer_team {
            return view;
        }
        let b = &self.buildings;
        let is_live = if view.kind.is_bridge() {
            self.fow.is_bridge_live_visible(
                &self.terrain,
                viewer_team,
                b.look[i] as usize,
                b.pos_x[i],
                b.pos_z[i],
            )
        } else {
            let half_ext = b.footprint_x[i].max(b.footprint_z[i]) as f32 * 0.5;
            self.fow
                .is_building_live_visible(viewer_team, b.pos_x[i], b.pos_z[i], half_ext)
        };
        let sight = if is_live {
            BuildingSight::Live
        } else {
            let remembered = self.last_seen_civ_state(viewer_team, b.ids[i]).map(|s| {
                if s.team == viewer_team {
                    LastSeenCivState {
                        team: NEUTRAL_ID,
                        owner: NEUTRAL_ID,
                        garrison_count: 0,
                        ruined: s.ruined,
                    }
                } else {
                    s
                }
            });
            BuildingSight::Remembered(remembered)
        };
        view.as_seen_by_enemy(sight)
    }

    fn derrick_view(&self, i: usize, view: BuildingView) -> BuildingView {
        let (team, progress) = (
            self.buildings.capture_team[i],
            self.buildings.capture_progress[i],
        );
        if team == NEUTRAL_ID || progress <= 0.0 {
            return view.without_capture();
        }
        BuildingView {
            progress: progress.clamp(0.0, 1.0),
            detail: team,
            flags: view.flags | BLDG_FLAG_CAPTURING,
            ..view
        }
    }

    fn production_building_view(&self, i: usize, view: BuildingView) -> BuildingView {
        let was = view.flags;
        let mut view = view.without_production();
        if (was & BLDG_FLAG_UNDER_CONSTRUCTION) != 0 {
            return view;
        }
        let queue = &self.buildings.queue[i];
        if let Some(unit) = queue
            .items
            .first()
            .filter(|_| (was & BLDG_FLAG_PRODUCING) != 0)
        {
            let ratio =
                (queue.progress_sec / self.vars.unit(*unit).build_time.max(0.1)).clamp(0.0, 1.0);
            view.detail = (ratio * 255.0).round() as u8;
            view.flags |= BLDG_FLAG_PRODUCING;
        }

        let docked_id = self.buildings.reloading_heli_id[i];
        if docked_id == 0 {
            return view;
        }
        let Some(docked) = self.units.index_of(docked_id) else {
            return view;
        };
        let (hp, max_hp) = (self.units.hp[docked], self.units.max_hp[docked]);
        let health = (hp / max_hp.max(1.0)).clamp(0.0, 1.0);
        let needs_repair = hp < max_hp - 0.5;
        match view.kind {
            BuildingKind::Factory => {
                view.flags |= BLDG_FLAG_REPAIRING_UNIT;
                view.progress = health;
            }
            BuildingKind::Helipad => {
                view.flags |= BLDG_FLAG_RELOADING_HELI;
                if needs_repair {
                    view.flags |= BLDG_FLAG_REPAIRING_UNIT;
                }
                let needs_rockets =
                    self.units.rocket_count[docked] < self.vars.helicopter.max_rockets;
                let reload = (self.units.reload_progress[docked] / self.vars.helicopter.rearm_time)
                    .clamp(0.0, 1.0);
                view.progress = match (needs_repair, needs_rockets) {
                    (true, true) => health.min(reload),
                    (true, false) => health,
                    (false, true) => reload,
                    (false, false) => 1.0,
                };
            }
            _ => {}
        }
        view
    }
}

impl BuildingView {
    /// Leaves out what someone on another team must not know:
    /// - what a production building is making, repairing or reloading
    /// - that a derrick out of sight is being captured
    /// - who is in a civilian building, and whether it is ruined, since it was last seen
    pub fn as_seen_by_enemy(self, sight: BuildingSight) -> Self {
        if self.kind.is_production() {
            return self.without_production();
        }
        let BuildingSight::Remembered(last_seen) = sight else {
            return self;
        };
        if self.kind.is_oil_derrick() {
            return self.without_capture();
        }
        let last_seen = last_seen.unwrap_or(LastSeenCivState {
            team: NEUTRAL_ID,
            owner: NEUTRAL_ID,
            garrison_count: 0,
            ruined: false,
        });
        let ruined = if last_seen.ruined {
            BLDG_FLAG_RUINED
        } else {
            0
        };
        let progress = if self.kind.is_bridge() {
            if last_seen.ruined {
                0.0
            } else {
                1.0
            }
        } else {
            self.progress
        };
        Self {
            team: last_seen.team,
            owner: last_seen.owner,
            progress,
            detail: last_seen.garrison_count,
            flags: self.flags & !BLDG_FLAG_RUINED | ruined,
            ..self
        }
    }

    fn without_production(self) -> Self {
        let activity = BLDG_FLAG_PRODUCING | BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT;
        let under_construction = (self.flags & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
        Self {
            progress: if under_construction {
                self.progress
            } else {
                1.0
            },
            detail: 0,
            flags: self.flags & !activity,
            ..self
        }
    }

    fn without_capture(self) -> Self {
        Self {
            progress: 1.0,
            detail: NEUTRAL_ID,
            flags: self.flags & !BLDG_FLAG_CAPTURING,
            ..self
        }
    }
}
