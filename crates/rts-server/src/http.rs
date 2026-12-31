//! HTTP/1.1 + WebSocket multiplexer sharing the game server's single TCP/TLS port.
//!
//! Peeks at the initial HTTP request head with `httparse`:
//! - `Upgrade: websocket` streams go straight to [`handle_ws_connection`] unchanged.
//! - Plain HTTP requests (such as `POST /api/bug-reports`, `OPTIONS`, `GET /healthz`)
//!   are served by `hyper` 1.x off the 20 Hz simulation tick loop.

use std::io::{self, Cursor};
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http::header::{
    ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN,
    CONTENT_TYPE, RETRY_AFTER,
};
use http::{HeaderValue, Method, Request, Response, StatusCode};
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, ReadBuf};
use tokio::sync::mpsc;

use crate::bug_reports::BugReportStore;
use crate::connection::{handle_ws_connection, InboundEvent};

const MAX_PEEK_BYTES: usize = 16 * 1024;
const HEADER_TIMEOUT: Duration = Duration::from_secs(10);
const BODY_TIMEOUT: Duration = Duration::from_secs(30);
const HTTP_CONN_TIMEOUT: Duration = Duration::from_secs(40);
const BUG_REPORT_PATH: &str = "/api/bug-reports";
const HEALTHZ_PATH: &str = "/healthz";
const CORS_ALLOW_METHODS: &str = "POST, OPTIONS";
const CORS_ALLOW_HEADERS: &str =
    "Content-Type, Content-Encoding, X-OA-Match-Id, X-OA-Reconnect-Token";
const CORP_HEADER_NAME: &str = "cross-origin-resource-policy";

/// Replays already-peeked header bytes before delegating reads/writes to the inner stream.
pub(crate) struct PrefixedStream<S> {
    prefix: Cursor<Vec<u8>>,
    inner: S,
}

impl<S> PrefixedStream<S> {
    fn new(prefix: Vec<u8>, inner: S) -> Self {
        Self {
            prefix: Cursor::new(prefix),
            inner,
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for PrefixedStream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let pos = self.prefix.position() as usize;
        let data = self.prefix.get_ref();
        if pos < data.len() {
            let remaining = &data[pos..];
            let to_copy = remaining.len().min(buf.remaining());
            buf.put_slice(&remaining[..to_copy]);
            self.prefix.set_position((pos + to_copy) as u64);
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for PrefixedStream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// Peeks the incoming HTTP head and dispatches either to WebSocket or HTTP/1.1 handling.
pub(crate) async fn dispatch_connection<S>(
    conn_id: u64,
    peer_ip: IpAddr,
    mut stream: S,
    inbound_tx: mpsc::UnboundedSender<InboundEvent>,
    bug_reports: Option<Arc<BugReportStore>>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut peek = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];

    let read_res = tokio::time::timeout(HEADER_TIMEOUT, async {
        loop {
            let n = stream.read(&mut chunk).await?;
            if n == 0 {
                // Clean EOF (e.g., TCP readiness probe connecting and immediately closing).
                return Ok::<(), io::Error>(());
            }
            peek.extend_from_slice(&chunk[..n]);
            if find_header_end(&peek).is_some() || peek.len() >= MAX_PEEK_BYTES {
                return Ok(());
            }
        }
    })
    .await;

    match read_res {
        Ok(Ok(())) if !peek.is_empty() => {}
        _ => return,
    }

    let is_ws = is_websocket_upgrade(&peek);
    let prefixed = PrefixedStream::new(peek, stream);

    if is_ws {
        handle_ws_connection(conn_id, prefixed, inbound_tx).await;
    } else {
        serve_bug_report_http(peer_ip, prefixed, bug_reports).await;
    }
}

/// Serves a single HTTP/1.1 request (such as `/api/bug-reports` or `/healthz`) via `hyper`.
pub(crate) async fn serve_bug_report_http<S>(
    peer_ip: IpAddr,
    stream: S,
    bug_reports: Option<Arc<BugReportStore>>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let io = TokioIo::new(stream);
    let service = service_fn(move |req| {
        let store = bug_reports.clone();
        async move { Ok::<_, std::convert::Infallible>(handle_http_request(req, peer_ip, store).await) }
    });
    let _ = tokio::time::timeout(
        HTTP_CONN_TIMEOUT,
        http1::Builder::new()
            .keep_alive(false)
            .serve_connection(io, service),
    )
    .await;
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn is_websocket_upgrade(buf: &[u8]) -> bool {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    let _ = req.parse(buf);
    req.headers.iter().any(|h| {
        h.name.eq_ignore_ascii_case("upgrade")
            && std::str::from_utf8(h.value)
                .is_ok_and(|v| v.trim().eq_ignore_ascii_case("websocket"))
    })
}

async fn handle_http_request(
    req: Request<Incoming>,
    peer_ip: std::net::IpAddr,
    bug_reports: Option<Arc<BugReportStore>>,
) -> Response<Full<Bytes>> {
    let path = req.uri().path();
    let method = req.method().clone();

    if path == HEALTHZ_PATH && method == Method::GET {
        let body = serde_json::json!({
            "ok": true,
            "commit": crate::GIT_COMMIT,
            "web_dir": false,
        })
        .to_string();
        return json_response(StatusCode::OK, body);
    }

    if path != BUG_REPORT_PATH {
        return json_response(
            StatusCode::NOT_FOUND,
            r#"{"code":"not_found","error":"Not found"}"#,
        );
    }

    let Some(store) = bug_reports else {
        return json_response(
            StatusCode::NOT_FOUND,
            r#"{"code":"disabled","error":"Bug report uploads are disabled on this server."}"#,
        );
    };

    let cors_origin = store.cors_origin().to_string();

    let mut resp = match method {
        Method::OPTIONS => Response::builder()
            .status(StatusCode::NO_CONTENT)
            .body(Full::new(Bytes::new()))
            .expect("valid empty response"),
        Method::POST => handle_bug_report_post(req, peer_ip, store).await,
        _ => json_response(
            StatusCode::METHOD_NOT_ALLOWED,
            r#"{"code":"method_not_allowed","error":"Method not allowed"}"#,
        ),
    };

    apply_cors_and_corp_headers(resp.headers_mut(), &cors_origin);
    resp
}

async fn handle_bug_report_post(
    req: Request<Incoming>,
    peer_ip: std::net::IpAddr,
    store: Arc<BugReportStore>,
) -> Response<Full<Bytes>> {
    let (parts, body) = req.into_parts();
    let max_bytes = store.max_bytes();
    let limited = Limited::new(body, max_bytes);

    let collected = match tokio::time::timeout(BODY_TIMEOUT, limited.collect()).await {
        Ok(Ok(c)) => c.to_bytes(),
        Ok(Err(err)) => {
            if err.is::<LengthLimitError>() {
                return json_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    format!(
                        r#"{{"code":"payload_too_large","error":"Bug report exceeds {max_bytes} byte limit."}}"#
                    ),
                );
            }
            return json_response(
                StatusCode::BAD_REQUEST,
                format!(
                    r#"{{"code":"read_error","error":"Failed to read request body: {}"}}"#,
                    escape_json_str(&err.to_string())
                ),
            );
        }
        Err(_) => {
            return json_response(
                StatusCode::REQUEST_TIMEOUT,
                r#"{"code":"timeout","error":"Timed out reading bug report upload body."}"#,
            );
        }
    };

    let ingest = store.ingest(peer_ip, &parts.headers, collected).await;
    let mut resp = json_response(ingest.status, ingest.body);
    if let Some(secs) = ingest.retry_after_secs {
        if let Ok(val) = HeaderValue::from_str(&secs.to_string()) {
            resp.headers_mut().insert(RETRY_AFTER, val);
        }
    }
    resp
}

fn json_response(status: StatusCode, body: impl Into<Bytes>) -> Response<Full<Bytes>> {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "application/json")
        .body(Full::new(body.into()))
        .expect("valid json response")
}

fn apply_cors_and_corp_headers(headers: &mut http::HeaderMap, cors_origin: &str) {
    if let Ok(origin) = HeaderValue::from_str(cors_origin) {
        headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    headers.insert(
        ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static(CORS_ALLOW_METHODS),
    );
    headers.insert(
        ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static(CORS_ALLOW_HEADERS),
    );
    headers.insert(CORP_HEADER_NAME, HeaderValue::from_static("cross-origin"));
}

fn escape_json_str(s: &str) -> String {
    let serialized = serde_json::to_string(s).unwrap_or_else(|_| "\"error\"".to_string());
    serialized
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .unwrap_or("error")
        .to_string()
}
