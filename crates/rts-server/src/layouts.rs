//! Map layouts for open lobbies. Making one takes up to a second or two, so a worker thread does
//! it while the players are still in the lobby.

use std::sync::Arc;

use rts_sim::map_layout::{self, MapLayout};

use crate::core::{Match, ServerCore};
use crate::lobby::{LayoutKey, LobbyError};

/// A layout that a worker thread finished.
pub(crate) struct FinishedLayout {
    match_id: u32,
    key: LayoutKey,
    layout: MapLayout,
}

/// The layout of an open lobby.
#[derive(Default)]
pub(crate) struct LobbyLayout {
    /// The latest one, which may be for earlier settings.
    finished: Option<(LayoutKey, Arc<MapLayout>)>,
    is_running: bool,
    /// The host's connection, if it asked to start before the layout was finished.
    start_requested_by: Option<u64>,
}

impl LobbyLayout {
    pub fn get(&self, key: LayoutKey) -> Option<Arc<MapLayout>> {
        let (finished, layout) = self.finished.as_ref()?;
        (*finished == key).then(|| Arc::clone(layout))
    }
}

pub(crate) fn make_layout((map, seed, teams, size): LayoutKey) -> MapLayout {
    map_layout::layout_for_seed(map, seed, teams, size)
        .expect("a resolved map supports the settings")
}

impl ServerCore {
    /// Makes the layout for a lobby's settings, unless it is there or being made. Each lobby has
    /// at most one worker.
    pub(crate) fn prepare_layout(&mut self, match_id: u32) {
        let Some(Match::Lobby(lobby)) = self.matches.get_mut(&match_id) else {
            return;
        };
        let Some(key) = lobby.info.layout_key() else {
            return;
        };
        if lobby.layout.is_running || lobby.layout.get(key).is_some() {
            return;
        }
        lobby.layout.is_running = true;
        let finished = self.layout_tx.clone();
        tokio::task::spawn_blocking(move || {
            let layout = make_layout(key);
            // Fails if the server has shut down.
            let _ = finished.send(FinishedLayout {
                match_id,
                key,
                layout,
            });
        });
    }

    /// Whether the match can start now. If not, it starts when the layout is finished.
    pub(crate) fn is_layout_ready(&mut self, match_id: u32, host: u64) -> bool {
        let Some(Match::Lobby(lobby)) = self.matches.get_mut(&match_id) else {
            return false;
        };
        let key = lobby.info.layout_key();
        if key.is_none_or(|key| lobby.layout.get(key).is_some()) {
            return true;
        }
        lobby.layout.start_requested_by = Some(host);
        self.prepare_layout(match_id);
        false
    }

    pub(crate) fn finish_layout(&mut self, done: FinishedLayout) {
        let FinishedLayout {
            match_id,
            key,
            layout,
        } = done;
        let Some(Match::Lobby(lobby)) = self.matches.get_mut(&match_id) else {
            return;
        };
        lobby.layout.is_running = false;
        lobby.layout.finished = Some((key, Arc::new(layout)));
        // The settings may have changed in the meantime.
        if lobby.info.layout_key().is_some_and(|now| now != key) {
            self.prepare_layout(match_id);
            return;
        }
        let Some(host) = lobby.layout.start_requested_by.take() else {
            return;
        };
        if self.match_of(host) == Some(match_id) {
            if let Err(LobbyError { code, message }) = self.start_match(host) {
                self.send_lobby_error(host, code, message);
            }
        }
    }
}
