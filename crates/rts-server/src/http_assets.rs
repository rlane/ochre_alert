//! HTTP/1.1 static web asset serving multiplexed on the same listener as WebSockets.
//!
//! Used when `rts-server` is started with `--web-dir` (typically in local dev behind Tailscale
//! Funnel). Every HTTP response carries native Cross-Origin Isolation headers (`COOP`/`COEP`/`CORP`)
//! so `SharedArrayBuffer` and multi-threaded WASM run on first load without a service worker.

use std::io;
use std::net::IpAddr;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, UNIX_EPOCH};

use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::sync::{mpsc, Semaphore};
use tokio::time::timeout;

use crate::bug_reports::BugReportStore;
use crate::config::WebAssetsConfig;
use crate::connection::{handle_ws_connection, InboundEvent};

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);
const KEEP_ALIVE_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_CONCURRENT_HTTP: usize = 128;

const COI_HEADERS: &str = "\
Cross-Origin-Opener-Policy: same-origin\r\n\
Cross-Origin-Embedder-Policy: require-corp\r\n\
Cross-Origin-Resource-Policy: same-origin\r\n\
X-Content-Type-Options: nosniff\r\n";

/// Prepared static web asset configuration shared across accepted connections.
pub(crate) struct WebAssets {
    root: PathBuf,
    index_path: PathBuf,
    env_label: Option<String>,
    allow_any_version: bool,
    http_semaphore: Arc<Semaphore>,
}

impl WebAssets {
    pub(crate) fn new(cfg: &WebAssetsConfig, allow_any_version: bool) -> io::Result<Self> {
        let root = std::fs::canonicalize(&cfg.dir).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!("failed to access web dir '{}': {err}", cfg.dir.display()),
            )
        })?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("web dir '{}' is not a directory", cfg.dir.display()),
            ));
        }
        let env_label = cfg
            .env_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let index_path = root.join("index.html");
        Ok(Self {
            root,
            index_path,
            env_label,
            allow_any_version,
            http_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_HTTP)),
        })
    }
}

/// Replays already-read bytes (an HTTP upgrade request) before delegating reads to `inner`.
struct PrefixedStream<S> {
    prefix: Vec<u8>,
    pos: usize,
    inner: S,
}

impl<S> PrefixedStream<S> {
    fn new(prefix: Vec<u8>, inner: S) -> Self {
        Self {
            prefix,
            pos: 0,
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
        if self.pos < self.prefix.len() {
            let remaining = &self.prefix[self.pos..];
            let to_copy = remaining.len().min(buf.remaining());
            buf.put_slice(&remaining[..to_copy]);
            self.pos += to_copy;
            if self.pos >= self.prefix.len() {
                self.prefix = Vec::new();
                self.pos = 0;
            }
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

/// Serves HTTP/1.1 static files (with keep-alive) or hands off WebSocket upgrades and
/// `/api/bug-reports` requests on the same socket.
pub(crate) async fn handle_http_or_ws_connection<S>(
    conn_id: u64,
    peer_ip: IpAddr,
    mut stream: S,
    assets: Arc<WebAssets>,
    bug_reports: Option<Arc<BugReportStore>>,
    inbound_tx: mpsc::UnboundedSender<InboundEvent>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut buf = Vec::with_capacity(2048);
    let mut scratch = [0u8; 4096];

    loop {
        let head_end = loop {
            if let Some(pos) = find_header_end(&buf) {
                break pos;
            }
            if buf.len() > MAX_HEADER_BYTES {
                let _ = write_simple_response(
                    &mut stream,
                    "431 Request Header Fields Too Large",
                    "Request headers too large\n",
                    false,
                    &[],
                    true,
                )
                .await;
                return;
            }
            let wait = if buf.is_empty() {
                KEEP_ALIVE_IDLE_TIMEOUT
            } else {
                HEADER_READ_TIMEOUT
            };
            match timeout(wait, stream.read(&mut scratch)).await {
                Ok(Ok(0)) => return,
                Ok(Ok(n)) => buf.extend_from_slice(&scratch[..n]),
                Ok(Err(_)) | Err(_) => return,
            }
        };

        let parsed = parse_request(&buf[..head_end]);
        let req = match parsed {
            Ok(req) => req,
            Err(()) => {
                let _ = write_simple_response(
                    &mut stream,
                    "400 Bad Request",
                    "Bad request\n",
                    false,
                    &[],
                    true,
                )
                .await;
                return;
            }
        };

        if req.is_ws_upgrade {
            let prefixed = PrefixedStream::new(buf, stream);
            handle_ws_connection(conn_id, prefixed, inbound_tx).await;
            return;
        }

        let raw_path = req
            .target
            .split_once('?')
            .map_or(req.target.as_str(), |(p, _)| p);

        if raw_path == "/api/bug-reports" {
            let prefixed = PrefixedStream::new(buf, stream);
            crate::http::serve_bug_report_http(peer_ip, prefixed, bug_reports).await;
            return;
        }

        buf.drain(..head_end);

        let keep_alive = match req.http_minor {
            1 => !req.conn_close && !req.has_body_header,
            0 => req.conn_keep_alive && !req.has_body_header,
            _ => false,
        };

        let Ok(_permit) = assets.http_semaphore.acquire().await else {
            return;
        };

        let is_head = req.method.eq_ignore_ascii_case("HEAD");
        if !req.method.eq_ignore_ascii_case("GET") && !is_head {
            if write_simple_response(
                &mut stream,
                "405 Method Not Allowed",
                "Method not allowed\n",
                !keep_alive,
                &[("Allow", "GET, HEAD")],
                true,
            )
            .await
            .is_err()
            {
                return;
            }
            if !keep_alive {
                return;
            }
            continue;
        }

        let still_ok = if raw_path == "/healthz" {
            let body = serde_json::json!({
                "commit": crate::GIT_COMMIT,
                "allow_any_version": assets.allow_any_version,
                "env": assets.env_label,
                "web_dir": true,
            })
            .to_string();
            write_bytes_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                "no-store",
                None,
                body.as_bytes(),
                is_head,
                !keep_alive,
            )
            .await
            .is_ok()
        } else {
            serve_static(
                &mut stream,
                &assets,
                raw_path,
                &req.if_none_match,
                is_head,
                !keep_alive,
            )
            .await
        };

        if !still_ok || !keep_alive || stream.flush().await.is_err() {
            return;
        }
    }
}

struct ParsedRequest {
    method: String,
    target: String,
    http_minor: u8,
    is_ws_upgrade: bool,
    conn_close: bool,
    conn_keep_alive: bool,
    has_body_header: bool,
    if_none_match: Vec<String>,
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|pos| pos + 4)
}

fn parse_request(head: &[u8]) -> Result<ParsedRequest, ()> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut req = httparse::Request::new(&mut headers);
    match req.parse(head) {
        Ok(httparse::Status::Complete(_)) => {}
        _ => return Err(()),
    }

    let method = req.method.ok_or(())?.to_string();
    let target = req.path.ok_or(())?.to_string();
    let http_minor = req.version.ok_or(())?;

    let mut upgrade_websocket = false;
    let mut conn_upgrade = false;
    let mut conn_close = false;
    let mut conn_keep_alive = false;
    let mut has_body_header = false;
    let mut if_none_match = Vec::new();

    for header in req.headers.iter() {
        let name = header.name;
        let Ok(value) = std::str::from_utf8(header.value) else {
            continue;
        };
        if name.eq_ignore_ascii_case("upgrade") {
            if has_token(value, "websocket") {
                upgrade_websocket = true;
            }
        } else if name.eq_ignore_ascii_case("connection") {
            if has_token(value, "upgrade") {
                conn_upgrade = true;
            }
            if has_token(value, "close") {
                conn_close = true;
            }
            if has_token(value, "keep-alive") {
                conn_keep_alive = true;
            }
        } else if name.eq_ignore_ascii_case("if-none-match") {
            if_none_match.push(value.to_string());
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            has_body_header = true;
        } else if name.eq_ignore_ascii_case("content-length") {
            match value.trim().parse::<u64>() {
                Ok(0) => {}
                _ => has_body_header = true,
            }
        }
    }

    let is_ws_upgrade = method.eq_ignore_ascii_case("GET") && upgrade_websocket && conn_upgrade;

    Ok(ParsedRequest {
        method,
        target,
        http_minor,
        is_ws_upgrade,
        conn_close,
        conn_keep_alive,
        has_body_header,
        if_none_match,
    })
}

fn has_token(header_value: &str, token: &str) -> bool {
    header_value
        .split(',')
        .any(|part| part.trim().eq_ignore_ascii_case(token))
}

fn percent_decode(input: &str) -> Result<String, ()> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(());
            }
            let hi = hex_digit(bytes[i + 1]).ok_or(())?;
            let lo = hex_digit(bytes[i + 2]).ok_or(())?;
            let decoded = (hi << 4) | lo;
            if decoded == 0 {
                return Err(());
            }
            out.push(decoded);
            i += 3;
        } else {
            if bytes[i] == 0 {
                return Err(());
            }
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| ())
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn resolve_relative_path(decoded: &str) -> Option<PathBuf> {
    if !decoded.starts_with('/') {
        return None;
    }
    let with_index = if decoded.ends_with('/') {
        format!("{decoded}index.html")
    } else {
        decoded.to_string()
    };

    let mut rel = PathBuf::new();
    for seg in with_index.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg == "."
            || seg == ".."
            || seg.starts_with('.')
            || seg.contains('\\')
            || seg.contains('\0')
        {
            return None;
        }
        let mut components = Path::new(seg).components();
        match (components.next(), components.next()) {
            (Some(Component::Normal(_)), None) => rel.push(seg),
            _ => return None,
        }
    }
    if rel.as_os_str().is_empty() {
        rel.push("index.html");
    }
    Some(rel)
}

async fn serve_static<S: AsyncWrite + Unpin>(
    stream: &mut S,
    assets: &WebAssets,
    raw_path: &str,
    if_none_match: &[String],
    is_head: bool,
    close: bool,
) -> bool {
    let Ok(decoded) = percent_decode(raw_path) else {
        return write_simple_response(
            stream,
            "400 Bad Request",
            "Invalid path encoding\n",
            close,
            &[],
            !is_head,
        )
        .await
        .is_ok();
    };

    let Some(rel) = resolve_relative_path(&decoded) else {
        return write_simple_response(stream, "404 Not Found", "Not found\n", close, &[], !is_head)
            .await
            .is_ok();
    };

    let candidate = assets.root.join(&rel);
    let Ok(canonical) = tokio::fs::canonicalize(&candidate).await else {
        return write_simple_response(stream, "404 Not Found", "Not found\n", close, &[], !is_head)
            .await
            .is_ok();
    };
    if !canonical.starts_with(&assets.root) {
        return write_simple_response(stream, "404 Not Found", "Not found\n", close, &[], !is_head)
            .await
            .is_ok();
    }

    let Ok(mut file) = File::open(&canonical).await else {
        return write_simple_response(stream, "404 Not Found", "Not found\n", close, &[], !is_head)
            .await
            .is_ok();
    };
    let Ok(meta) = file.metadata().await else {
        return write_simple_response(stream, "404 Not Found", "Not found\n", close, &[], !is_head)
            .await
            .is_ok();
    };

    if meta.is_dir() {
        if raw_path.starts_with('/')
            && !raw_path.starts_with("//")
            && !raw_path.contains('\r')
            && !raw_path.contains('\n')
        {
            let location = format!("{raw_path}/");
            return write_simple_response(
                stream,
                "301 Moved Permanently",
                "",
                close,
                &[("Location", location.as_str())],
                false,
            )
            .await
            .is_ok();
        }
        return write_simple_response(stream, "404 Not Found", "Not found\n", close, &[], !is_head)
            .await
            .is_ok();
    }
    if !meta.is_file() {
        return write_simple_response(stream, "404 Not Found", "Not found\n", close, &[], !is_head)
            .await
            .is_ok();
    }

    let cache_control = if decoded.starts_with("/assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());

    if canonical == assets.index_path {
        let mut raw = Vec::with_capacity(meta.len() as usize);
        if file.read_to_end(&mut raw).await.is_err() {
            return false;
        }
        let body = match String::from_utf8(raw) {
            Ok(html) => inject_index_meta(&html, assets.env_label.as_deref()).into_bytes(),
            Err(err) => err.into_bytes(),
        };
        let env_hash = assets
            .env_label
            .as_deref()
            .map_or(0u64, |label| fnv1a_64(label.as_bytes()));
        let etag = format!("\"{:x}-{mtime_ns:x}-{env_hash:x}\"", body.len());
        if etag_matches(if_none_match, &etag) {
            return write_not_modified(stream, &etag, cache_control, close)
                .await
                .is_ok();
        }
        return write_bytes_response(
            stream,
            "200 OK",
            "text/html; charset=utf-8",
            cache_control,
            Some(&etag),
            &body,
            is_head,
            close,
        )
        .await
        .is_ok();
    }

    let len = meta.len();
    let etag = format!("\"{len:x}-{mtime_ns:x}\"");
    if etag_matches(if_none_match, &etag) {
        return write_not_modified(stream, &etag, cache_control, close)
            .await
            .is_ok();
    }

    let content_type = mime_type_for(&canonical);
    let conn_val = if close { "close" } else { "keep-alive" };
    let header = format!(
        "HTTP/1.1 200 OK\r\n\
Content-Type: {content_type}\r\n\
Content-Length: {len}\r\n\
Cache-Control: {cache_control}\r\n\
ETag: {etag}\r\n\
Connection: {conn_val}\r\n\
{COI_HEADERS}\r\n"
    );
    if stream.write_all(header.as_bytes()).await.is_err() {
        return false;
    }
    if is_head {
        return true;
    }
    match tokio::io::copy(&mut file.take(len), stream).await {
        Ok(copied) => copied == len,
        Err(_) => false,
    }
}

fn inject_index_meta(html: &str, env_label: Option<&str>) -> String {
    let mut tags = String::from("<meta name=\"ochre-server\" content=\"same-origin\" />");
    if let Some(label) = env_label {
        tags.push_str("<meta name=\"ochre-env\" content=\"");
        tags.push_str(&escape_html_attr(label));
        tags.push_str("\" />");
    }

    let lower = html.to_ascii_lowercase();
    if let Some(start) = lower.find("<head") {
        let after = &lower[start + 5..];
        let valid_open = after
            .as_bytes()
            .first()
            .is_some_and(|b| *b == b'>' || b.is_ascii_whitespace());
        if valid_open {
            if let Some(gt_rel) = after.find('>') {
                let insert_at = start + 5 + gt_rel + 1;
                let mut out = String::with_capacity(html.len() + tags.len());
                out.push_str(&html[..insert_at]);
                out.push_str(&tags);
                out.push_str(&html[insert_at..]);
                return out;
            }
        }
    }
    format!("{tags}{html}")
}

fn escape_html_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn etag_matches(headers: &[String], etag: &str) -> bool {
    let target = etag.strip_prefix("W/").unwrap_or(etag);
    for header in headers {
        for candidate in header.split(',') {
            let trimmed = candidate.trim();
            if trimmed == "*" {
                return true;
            }
            let normalized = trimmed.strip_prefix("W/").unwrap_or(trimmed);
            if normalized == target {
                return true;
            }
        }
    }
    false
}

fn mime_type_for(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("json" | "map") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

async fn write_not_modified<S: AsyncWrite + Unpin>(
    stream: &mut S,
    etag: &str,
    cache_control: &str,
    close: bool,
) -> io::Result<()> {
    let conn_val = if close { "close" } else { "keep-alive" };
    let header = format!(
        "HTTP/1.1 304 Not Modified\r\n\
ETag: {etag}\r\n\
Cache-Control: {cache_control}\r\n\
Connection: {conn_val}\r\n\
{COI_HEADERS}\r\n"
    );
    stream.write_all(header.as_bytes()).await
}

#[allow(clippy::too_many_arguments)]
async fn write_bytes_response<S: AsyncWrite + Unpin>(
    stream: &mut S,
    status: &str,
    content_type: &str,
    cache_control: &str,
    etag: Option<&str>,
    body: &[u8],
    is_head: bool,
    close: bool,
) -> io::Result<()> {
    let conn_val = if close { "close" } else { "keep-alive" };
    let etag_line = etag.map_or_else(String::new, |tag| format!("ETag: {tag}\r\n"));
    let header = format!(
        "HTTP/1.1 {status}\r\n\
Content-Type: {content_type}\r\n\
Content-Length: {}\r\n\
Cache-Control: {cache_control}\r\n\
{etag_line}\
Connection: {conn_val}\r\n\
{COI_HEADERS}\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if !is_head && !body.is_empty() {
        stream.write_all(body).await?;
    }
    Ok(())
}

async fn write_simple_response<S: AsyncWrite + Unpin>(
    stream: &mut S,
    status: &str,
    body: &str,
    close: bool,
    extra_headers: &[(&str, &str)],
    send_body: bool,
) -> io::Result<()> {
    let conn_val = if close { "close" } else { "keep-alive" };
    let mut extras = String::new();
    for (k, v) in extra_headers {
        extras.push_str(k);
        extras.push_str(": ");
        extras.push_str(v);
        extras.push_str("\r\n");
    }
    let header = format!(
        "HTTP/1.1 {status}\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
Content-Length: {}\r\n\
{extras}\
Connection: {conn_val}\r\n\
{COI_HEADERS}\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if send_body && !body.is_empty() {
        stream.write_all(body.as_bytes()).await?;
    }
    Ok(())
}
