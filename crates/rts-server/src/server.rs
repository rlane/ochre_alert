//! Authoritative multi-match WebSocket game server (`tokio` + `tokio-tungstenite` + `rts-sim`).
//!
//! One task, [`ServerCore`], owns all lobbies and matches. Each socket has tasks of its own that
//! exchange messages with it, so that a slow client cannot hold up the others.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, oneshot};
use tokio_rustls::TlsAcceptor;

use crate::bug_reports::BugReportStore;
use crate::config::ServerConfig;
use crate::connection::{handle_ws_connection, InboundEvent};
use crate::core::ServerCore;
use crate::handle::{ServerHandle, Shared};
use crate::http::dispatch_connection;
use crate::http_assets::{handle_http_or_ws_connection, WebAssets};
use crate::tls::load_tls_acceptor;

/// Authoritative game server entry point.
pub struct GameServer;

impl GameServer {
    /// Spawns a live authoritative WebSocket game server on the current Tokio runtime.
    pub async fn spawn(config: ServerConfig) -> std::io::Result<ServerHandle> {
        let web_assets = match config.web_assets.as_ref() {
            Some(cfg) => Some(Arc::new(WebAssets::new(cfg, config.allow_any_version)?)),
            None => None,
        };
        let tls_acceptor = match config.tls.as_ref() {
            Some(tls_cfg) => Some(load_tls_acceptor(tls_cfg)?),
            None => None,
        };
        let tls_enabled = tls_acceptor.is_some();

        let (listener, addr) = Listener::bind(&config).await?;

        let shared = Arc::new(Shared::default());

        let (inbound_tx, inbound_rx) = mpsc::unbounded_channel();
        let (control_tx, control_rx) = mpsc::unbounded_channel();
        let (accept_shutdown_tx, mut accept_shutdown_rx) = oneshot::channel::<()>();

        let bug_reports = config
            .bug_reports
            .clone()
            .map(|br_cfg| Arc::new(BugReportStore::new(br_cfg, control_tx.clone())));

        let accept_tx = inbound_tx.clone();
        tokio::spawn(async move {
            let mut next_conn_id = 1u64;
            loop {
                tokio::select! {
                    _ = &mut accept_shutdown_rx => break,
                    res = listener.accept() => {
                        let Ok((stream, peer_ip)) = res else { break };
                        let conn_id = next_conn_id;
                        next_conn_id = next_conn_id.wrapping_add(1).max(1);
                        let tx = accept_tx.clone();
                        let tls = tls_acceptor.clone();
                        let assets = web_assets.clone();
                        let br = bug_reports.clone();
                        match stream {
                            Stream::Tcp(stream) => {
                                let _ = stream.set_nodelay(true);
                                tokio::spawn(serve_connection(conn_id, peer_ip, stream, tls, assets, br, tx));
                            }
                            #[cfg(unix)]
                            Stream::Unix(stream) => {
                                tokio::spawn(serve_connection(conn_id, peer_ip, stream, tls, assets, br, tx));
                            }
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

enum Stream {
    Tcp(TcpStream),
    #[cfg(unix)]
    Unix(UnixStream),
}

enum Listener {
    Tcp(TcpListener),
    #[cfg(unix)]
    Unix(UnixListener),
}

impl Listener {
    /// Also returns the address, which means nothing for a unix socket.
    async fn bind(config: &ServerConfig) -> io::Result<(Self, SocketAddr)> {
        let Some(path) = &config.unix_socket else {
            let listener = TcpListener::bind(config.bind_addr).await?;
            let addr = listener.local_addr()?;
            return Ok((Self::Tcp(listener), addr));
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            // A server that crashed leaves its socket file behind, and binding would fail.
            if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket()) {
                std::fs::remove_file(path)?;
            }
            Ok((Self::Unix(UnixListener::bind(path)?), config.bind_addr))
        }
        #[cfg(not(unix))]
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("no unix sockets here: {}", path.display()),
        ))
    }

    async fn accept(&self) -> io::Result<(Stream, IpAddr)> {
        match self {
            Self::Tcp(listener) => {
                let (stream, peer) = listener.accept().await?;
                Ok((Stream::Tcp(stream), peer.ip()))
            }
            #[cfg(unix)]
            Self::Unix(listener) => Ok((
                Stream::Unix(listener.accept().await?.0),
                IpAddr::V4(Ipv4Addr::LOCALHOST),
            )),
        }
    }
}

async fn serve_connection<S>(
    conn_id: u64,
    peer_ip: IpAddr,
    stream: S,
    tls: Option<TlsAcceptor>,
    web_assets: Option<Arc<WebAssets>>,
    bug_reports: Option<Arc<BugReportStore>>,
    inbound_tx: mpsc::UnboundedSender<InboundEvent>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    match tls {
        // A failed handshake is dropped quietly (e.g., a plain ws:// probe).
        Some(tls) => {
            if let Ok(stream) = tls.accept(stream).await {
                dispatch_stream(
                    conn_id,
                    peer_ip,
                    stream,
                    web_assets,
                    bug_reports,
                    inbound_tx,
                )
                .await;
            }
        }
        None => {
            dispatch_stream(
                conn_id,
                peer_ip,
                stream,
                web_assets,
                bug_reports,
                inbound_tx,
            )
            .await;
        }
    }
}

async fn dispatch_stream<S>(
    conn_id: u64,
    peer_ip: IpAddr,
    stream: S,
    web_assets: Option<Arc<WebAssets>>,
    bug_reports: Option<Arc<BugReportStore>>,
    inbound_tx: mpsc::UnboundedSender<InboundEvent>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    match (web_assets, bug_reports) {
        (Some(assets), br) => {
            handle_http_or_ws_connection(conn_id, peer_ip, stream, assets, br, inbound_tx).await;
        }
        (None, Some(br)) => {
            dispatch_connection(conn_id, peer_ip, stream, inbound_tx, Some(br)).await;
        }
        (None, None) => {
            handle_ws_connection(conn_id, stream, inbound_tx).await;
        }
    }
}
