//! How the program that embeds the server controls and inspects it.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use rts_sim::World;
use tokio::sync::{mpsc, oneshot, Notify};

use crate::config::MatchSettings;
use crate::metrics::ServerMetrics;
use crate::running_match::SharedWorld;

/// Final report returned by [`ServerHandle::shutdown`].
#[derive(Debug, Clone)]
pub struct ServerShutdownReport {
    pub metrics: ServerMetrics,
    pub replay_bytes: Option<Vec<u8>>,
}

/// State that the server task updates and the [`ServerHandle`] reads.
#[derive(Default)]
pub(crate) struct Shared {
    /// Worlds of all open lobbies and running matches, by match ID.
    pub worlds: RwLock<BTreeMap<u32, SharedWorld>>,
    pub metrics: Mutex<ServerMetrics>,
    /// Told when a draining server has no matches left.
    pub drained: Notify,
}

impl Shared {
    pub fn metrics(&self) -> MutexGuard<'_, ServerMetrics> {
        self.metrics.lock().expect("metrics mutex poisoned")
    }
}

/// Authorized read handle to a live running match's world & metadata for enriching uploaded
/// multiplayer bug reports off the simulation tick loop.
pub(crate) struct MatchSnapshotSource {
    pub world: SharedWorld,
    pub settings: MatchSettings,
    pub map: rts_sim::types::MapId,
    pub bot_profiles: Vec<String>,
    pub player_count: u8,
}

/// Requests from the [`ServerHandle`] or HTTP handlers to the server task.
pub(crate) enum ControlEvent {
    OpenLobby {
        settings: MatchSettings,
        slot_teams: Vec<u8>,
        reply: oneshot::Sender<Option<u32>>,
    },
    AuthorizeMatchSnapshot {
        match_id: u32,
        reconnect_token: u64,
        reply: oneshot::Sender<Option<MatchSnapshotSource>>,
    },
    SnapshotReplay(oneshot::Sender<Option<Vec<u8>>>),
    SetDraining(bool),
    Shutdown,
}

/// Read access to one match's authoritative [`World`].
#[derive(Clone)]
pub struct MatchWorld(SharedWorld);

impl MatchWorld {
    /// Runs `f` on the world, or returns `None` if the match has not started.
    pub fn read<R>(&self, f: impl FnOnce(&World) -> R) -> Option<R> {
        self.0
            .read()
            .expect("world rwlock poisoned")
            .as_ref()
            .map(f)
    }
}

/// Live handle to a running authoritative [`GameServer`](crate::GameServer).
pub struct ServerHandle {
    pub(crate) addr: SocketAddr,
    pub(crate) tls_enabled: bool,
    pub(crate) shared: Arc<Shared>,
    pub(crate) control_tx: mpsc::UnboundedSender<ControlEvent>,
    pub(crate) join_handle: tokio::task::JoinHandle<ServerShutdownReport>,
}

impl ServerHandle {
    /// Bound socket address (especially useful when bound to `127.0.0.1:0`).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Returns `true` if this server is serving TLS-encrypted `wss://` connections.
    pub fn is_tls(&self) -> bool {
        self.tls_enabled
    }

    /// WebSocket URL (`wss://<addr>` when TLS is enabled, `ws://<addr>` otherwise).
    pub fn ws_url(&self) -> String {
        let scheme = if self.tls_enabled { "wss" } else { "ws" };
        format!("{scheme}://{}", self.addr)
    }

    /// HTTP URL (`https://<addr>` when TLS is enabled, `http://<addr>` otherwise).
    pub fn http_url(&self) -> String {
        let scheme = if self.tls_enabled { "https" } else { "http" };
        format!("{scheme}://{}", self.addr)
    }

    /// The authoritative world of a match. It stays readable after the match has ended.
    pub fn match_world(&self, match_id: u32) -> Option<MatchWorld> {
        let map = self.shared.worlds.read().expect("worlds rwlock poisoned");
        map.get(&match_id).cloned().map(MatchWorld)
    }

    /// Runs a read-only closure against a specific `match_id`'s authoritative [`World`].
    pub fn with_match_world<R>(&self, match_id: u32, f: impl FnOnce(&World) -> R) -> Option<R> {
        self.match_world(match_id)?.read(f)
    }

    /// Runs a mutable closure against a specific `match_id`'s authoritative [`World`].
    pub fn with_match_world_mut<R>(
        &self,
        match_id: u32,
        f: impl FnOnce(&mut World) -> R,
    ) -> Option<R> {
        let MatchWorld(world) = self.match_world(match_id)?;
        let mut guard = world.write().expect("world rwlock poisoned");
        guard.as_mut().map(f)
    }

    /// Number of currently live lobbies + running matches on this server.
    pub fn active_match_count(&self) -> usize {
        self.shared.metrics().active_matches
    }

    /// Returns a snapshot of current server metrics.
    pub fn metrics(&self) -> ServerMetrics {
        self.shared.metrics().clone()
    }

    /// Requests the Zstd-compressed replay so far of the first running match, or else of the
    /// last match to finish.
    pub async fn request_replay_bytes(&self) -> Option<Vec<u8>> {
        let (reply, rx) = oneshot::channel();
        let _ = self.control_tx.send(ControlEvent::SnapshotReplay(reply));
        rx.await.ok().flatten()
    }

    /// Opens a lobby of empty slots with exact `settings`, for programs that embed the server.
    /// Slot `i` is on team `slot_teams[i]`, or on a balanced team if that is missing. The first
    /// client to join becomes the host. Returns the match ID, or `None` if the server is full.
    pub async fn open_lobby(&self, settings: MatchSettings, slot_teams: Vec<u8>) -> Option<u32> {
        let (reply, rx) = oneshot::channel();
        let _ = self.control_tx.send(ControlEvent::OpenLobby {
            settings,
            slot_teams,
            reply,
        });
        rx.await.ok().flatten()
    }

    /// Starts or stops refusing new matches. Open lobbies can still start, and players can still
    /// rejoin running matches.
    pub fn set_draining(&self, draining: bool) {
        let _ = self.control_tx.send(ControlEvent::SetDraining(draining));
    }

    /// Waits until the server drains and its last match is over. It goes on running.
    pub async fn drained(&self) {
        self.shared.drained.notified().await;
    }

    /// Cleanly shuts down the server and returns final metrics + optional Zstd replay bytes.
    pub async fn shutdown(self) -> ServerShutdownReport {
        let _ = self.control_tx.send(ControlEvent::Shutdown);
        let shared = self.shared;
        self.join_handle
            .await
            .unwrap_or_else(|_| ServerShutdownReport {
                metrics: shared.metrics().clone(),
                replay_bytes: None,
            })
    }
}
