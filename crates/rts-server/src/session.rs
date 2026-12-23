//! One client's view of a running match: who it may see as, and what it has been sent.

use std::collections::BTreeMap;

use rts_proto::{
    compute_fow_patch, ClientDeltaEncoder, FowPatchRun, OmniscientTickView, ServerMessage,
    NO_PLAYER, OMNISCIENT_TEAM,
};

/// Whose eyes a client sees through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Viewer {
    Player {
        player_id: u8,
        team_id: u8,
    },
    /// `view_team` is `OMNISCIENT_TEAM` or the team whose Fog of War applies.
    Spectator {
        view_team: u8,
    },
}

impl Viewer {
    pub fn player_id(self) -> u8 {
        match self {
            Self::Player { player_id, .. } => player_id,
            Self::Spectator { .. } => NO_PLAYER,
        }
    }

    pub fn team(self) -> u8 {
        match self {
            Self::Player { team_id, .. } => team_id,
            Self::Spectator { view_team } => view_team,
        }
    }

    pub fn is_spectator(self) -> bool {
        matches!(self, Self::Spectator { .. })
    }

    /// Whether messages meant for `team` alone may go to this viewer.
    pub fn hears_team(self, team: u8) -> bool {
        self.team() == team || (self.is_spectator() && self.team() == OMNISCIENT_TEAM)
    }
}

/// A human player or spectator of a running match. It outlives the connection, so that the client
/// can come back with the token.
pub(crate) struct ClientSession {
    /// `None` while disconnected.
    pub conn_id: Option<u64>,
    pub reconnect_token: u64,
    pub viewer: Viewer,
    pub encoder: ClientDeltaEncoder,
    /// The next snapshot must not build on earlier ones, because the client does not have them.
    pub needs_baseline: bool,
}

impl ClientSession {
    pub fn new(conn_id: u64, reconnect_token: u64, viewer: Viewer) -> Self {
        Self {
            conn_id: Some(conn_id),
            reconnect_token,
            viewer,
            encoder: ClientDeltaEncoder::new(viewer.player_id(), viewer.team()),
            needs_baseline: true,
        }
    }

    pub fn set_view_team(&mut self, view_team: u8) {
        self.viewer = Viewer::Spectator { view_team };
        self.encoder.set_viewer_team(view_team);
        self.needs_baseline = true;
    }

    /// Hands the session to a new connection and returns the one it replaces.
    pub fn reconnect(&mut self, conn_id: u64) -> Option<u64> {
        self.encoder.reset_for_reconnect();
        self.needs_baseline = true;
        self.conn_id.replace(conn_id)
    }

    pub fn encode_baseline(&mut self, tick: &OmniscientTickView, fow: &[u8]) -> ServerMessage {
        self.needs_baseline = false;
        ServerMessage::FullBaselineSnapshot(Box::new(self.encoder.build_baseline(tick, fow)))
    }

    /// The snapshot of this tick: what changed since the last one, or everything if necessary.
    pub fn encode_tick(&mut self, tick: &OmniscientTickView, fow: &TeamFow) -> ServerMessage {
        let team = self.viewer.team();
        if self.needs_baseline {
            return self.encode_baseline(tick, fow.grid(team));
        }
        let delta = self
            .encoder
            .build_delta_with_fow_patch(tick, fow.grid(team), fow.patch(team));
        ServerMessage::DeltaSnapshot(Box::new(delta))
    }
}

/// Fog of War of every team someone watches as, this tick and the one before. Teammates share the
/// patch from one to the other, which is expensive to compute on large maps. The buffers are
/// reused because one grid takes 147 KB on a 384x384 map.
#[derive(Default)]
pub(crate) struct TeamFow {
    current: BTreeMap<u8, Vec<u8>>,
    previous: BTreeMap<u8, Vec<u8>>,
    /// The teams whose grids are up to date. Other grids are left over from earlier ticks.
    current_teams: Vec<u8>,
    previous_teams: Vec<u8>,
    current_tick: Option<u32>,
    /// Tick that `patches` start from.
    previous_tick: Option<u32>,
    patches: BTreeMap<u8, Vec<FowPatchRun>>,
}

impl TeamFow {
    /// Moves on to the next tick. `extract` must fill in the grids of `teams`.
    pub fn advance(
        &mut self,
        teams: Vec<u8>,
        extract: impl FnOnce(&[u8], &mut BTreeMap<u8, Vec<u8>>) -> OmniscientTickView,
    ) -> OmniscientTickView {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.previous_teams = std::mem::replace(&mut self.current_teams, teams);
        self.previous_tick = self.current_tick;
        let tick = extract(&self.current_teams, &mut self.current);
        self.current_tick = Some(tick.tick);

        self.patches.clear();
        for team in &self.current_teams {
            if !self.previous_teams.contains(team) {
                continue;
            }
            if let (Some(prev), Some(curr)) = (self.previous.get(team), self.current.get(team)) {
                if prev.len() == curr.len() {
                    self.patches.insert(*team, compute_fow_patch(prev, curr));
                }
            }
        }
        tick
    }

    /// Empty for omniscient viewers.
    fn grid(&self, team: u8) -> &[u8] {
        self.current.get(&team).map_or(&[], Vec::as_slice)
    }

    fn patch(&self, team: u8) -> Option<(u32, &[FowPatchRun])> {
        Some((self.previous_tick?, self.patches.get(&team)?.as_slice()))
    }
}
