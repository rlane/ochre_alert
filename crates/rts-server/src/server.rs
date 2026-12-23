//! Authoritative multi-match WebSocket game server (`tokio` + `tokio-tungstenite` + `rts-sim`).
//!
//! One task, [`ServerCore`], owns all lobbies and matches. Each socket has tasks of its own that
//! exchange messages with it, so that a slow client cannot hold up the others.

use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};

use crate::config::ServerConfig;
use crate::connection::handle_ws_connection;
use crate::core::ServerCore;
use crate::handle::{ServerHandle, Shared};
use crate::tls::load_tls_acceptor;

/// Authoritative game server entry point.
pub struct GameServer;

impl GameServer {
    /// Spawns a live authoritative WebSocket game server on the current Tokio runtime.
    pub async fn spawn(config: ServerConfig) -> std::io::Result<ServerHandle> {
        let tls_acceptor = match config.tls.as_ref() {
            Some(tls_cfg) => Some(load_tls_acceptor(tls_cfg)?),
            None => None,
        };
        let tls_enabled = tls_acceptor.is_some();

        let listener = TcpListener::bind(config.bind_addr).await?;
        let addr = listener.local_addr()?;

        let shared = Arc::new(Shared::default());

        let (inbound_tx, inbound_rx) = mpsc::unbounded_channel();
        let (control_tx, control_rx) = mpsc::unbounded_channel();
        let (accept_shutdown_tx, mut accept_shutdown_rx) = oneshot::channel::<()>();

        let accept_tx = inbound_tx.clone();
        tokio::spawn(async move {
            let mut next_conn_id = 1u64;
            loop {
                tokio::select! {
                    _ = &mut accept_shutdown_rx => break,
                    res = listener.accept() => {
                        match res {
                            Ok((stream, _peer)) => {
                                let conn_id = next_conn_id;
                                next_conn_id = next_conn_id.wrapping_add(1).max(1);
                                let tx = accept_tx.clone();
                                let acceptor = tls_acceptor.clone();
                                tokio::spawn(async move {
                                    let _ = stream.set_nodelay(true);
                                    match acceptor {
                                        Some(tls) => match tls.accept(stream).await {
                                            Ok(tls_stream) => {
                                                handle_ws_connection(conn_id, tls_stream, tx).await;
                                            }
                                            Err(_) => {
                                                // TLS handshake failed (e.g., plain ws:// probe); drop quietly.
                                            }
                                        },
                                        None => {
                                            handle_ws_connection(conn_id, stream, tx).await;
                                        }
                                    }
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        });

        let core_shared = Arc::clone(&shared);

        let join_handle = tokio::spawn(async move {
            let mut core = ServerCore::new(config, core_shared);
            let report = core.run(inbound_rx, control_rx).await;
            let _ = accept_shutdown_tx.send(());
            report
        });

        Ok(ServerHandle {
            addr,
            tls_enabled,
            shared,
            control_tx,
            join_handle,
        })
    }
}
