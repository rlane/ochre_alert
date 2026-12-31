//! HTTP bug report ingestion, validation, rate limiting, disk quota, multiplayer world-state
//! enrichment, atomic `.oabug.json` storage, and CLI directory listing.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use flate2::read::GzDecoder;
use http::{HeaderMap, StatusCode};
use rts_proto::{encode_base64, BugReportBundle};
use rts_sim::World;
use serde::Serialize;
use tokio::sync::{mpsc, oneshot, Semaphore};

use crate::config::BugReportConfig;
use crate::handle::{ControlEvent, MatchSnapshotSource};

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
const MAX_DESCRIPTION_BYTES: usize = 32 * 1024;
const SNAPSHOT_AUTH_TIMEOUT: Duration = Duration::from_secs(2);
const HEADER_MATCH_ID: &str = "x-oa-match-id";
const HEADER_RECONNECT_TOKEN: &str = "x-oa-reconnect-token";

/// Structured result of handling one `POST /api/bug-reports` request.
pub(crate) struct IngestResponse {
    pub status: StatusCode,
    pub body: String,
    pub retry_after_secs: Option<u64>,
}

impl IngestResponse {
    fn error(status: StatusCode, code: &str, message: impl Into<String>) -> Self {
        let body = serde_json::json!({
            "code": code,
            "error": message.into(),
        })
        .to_string();
        Self {
            status,
            body,
            retry_after_secs: None,
        }
    }

    fn rate_limited(retry_after_secs: u64, message: impl Into<String>) -> Self {
        let body = serde_json::json!({
            "code": "rate_limited",
            "error": message.into(),
        })
        .to_string();
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            body,
            retry_after_secs: Some(retry_after_secs.max(1)),
        }
    }
}

#[derive(Serialize)]
struct UploadSuccessBody {
    id: String,
    filename: String,
    size_bytes: usize,
    received_at: String,
    enriched_server_state: bool,
}

/// Summary row returned by [`list_bug_reports`] for CLI triage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BugReportListEntry {
    pub filename: String,
    pub size_bytes: u64,
    pub mode: String,
    pub tick: u32,
    pub git_commit: Option<String>,
    pub description: String,
}

struct RateLimiter {
    per_ip: HashMap<IpAddr, VecDeque<Instant>>,
    global: VecDeque<Instant>,
    per_ip_limit: u32,
    per_ip_window: Duration,
    global_limit: u32,
    global_window: Duration,
}

impl RateLimiter {
    fn new(cfg: &BugReportConfig) -> Self {
        Self {
            per_ip: HashMap::new(),
            global: VecDeque::new(),
            per_ip_limit: cfg.per_ip_limit,
            per_ip_window: cfg.per_ip_window,
            global_limit: cfg.global_limit,
            global_window: cfg.global_window,
        }
    }

    fn check_and_record(&mut self, ip: IpAddr, now: Instant) -> Result<(), u64> {
        // Prune expired global timestamps.
        while let Some(&front) = self.global.front() {
            if now.saturating_duration_since(front) >= self.global_window {
                self.global.pop_front();
            } else {
                break;
            }
        }
        if self.global_limit > 0 && self.global.len() >= self.global_limit as usize {
            let wait = self
                .global
                .front()
                .map(|&t| {
                    self.global_window
                        .saturating_sub(now.saturating_duration_since(t))
                        .as_secs()
                })
                .unwrap_or(60)
                .max(1);
            return Err(wait);
        }

        // Prune expired per-IP entries periodically.
        let window = self.per_ip_window;
        self.per_ip.retain(|_, q| {
            while let Some(&front) = q.front() {
                if now.saturating_duration_since(front) >= window {
                    q.pop_front();
                } else {
                    break;
                }
            }
            !q.is_empty()
        });

        let queue = self.per_ip.entry(ip).or_default();
        if self.per_ip_limit > 0 && queue.len() >= self.per_ip_limit as usize {
            let wait = queue
                .front()
                .map(|&t| {
                    window
                        .saturating_sub(now.saturating_duration_since(t))
                        .as_secs()
                })
                .unwrap_or(60)
                .max(1);
            return Err(wait);
        }

        queue.push_back(now);
        self.global.push_back(now);
        Ok(())
    }
}

/// Shared state for validating and storing uploaded `.oabug.json` bug reports.
pub(crate) struct BugReportStore {
    config: BugReportConfig,
    semaphore: Arc<Semaphore>,
    rate_limiter: Mutex<RateLimiter>,
    control_tx: mpsc::UnboundedSender<ControlEvent>,
}

impl BugReportStore {
    pub fn new(config: BugReportConfig, control_tx: mpsc::UnboundedSender<ControlEvent>) -> Self {
        let semaphore = Arc::new(Semaphore::new(config.max_concurrent_uploads.max(1)));
        let rate_limiter = Mutex::new(RateLimiter::new(&config));
        Self {
            config,
            semaphore,
            rate_limiter,
            control_tx,
        }
    }

    pub fn max_bytes(&self) -> usize {
        self.config.max_bytes
    }

    pub fn cors_origin(&self) -> &str {
        &self.config.cors_origin
    }

    pub async fn ingest(
        &self,
        peer_ip: IpAddr,
        headers: &HeaderMap,
        wire_body: Bytes,
    ) -> IngestResponse {
        // 1. Bound concurrent in-flight uploads.
        let Ok(_permit) = Arc::clone(&self.semaphore).try_acquire_owned() else {
            return IngestResponse::error(
                StatusCode::SERVICE_UNAVAILABLE,
                "server_busy",
                "Too many concurrent bug report uploads; please retry shortly.",
            );
        };

        // 2. Sliding-window rate limit per effective client IP and globally.
        let client_ip = effective_client_ip(peer_ip, headers, self.config.trust_proxy);
        if let Err(retry_after) = self
            .rate_limiter
            .lock()
            .expect("rate limiter mutex poisoned")
            .check_and_record(client_ip, Instant::now())
        {
            return IngestResponse::rate_limited(
                retry_after,
                format!("Rate limit exceeded. Try again in {retry_after}s."),
            );
        }

        // 3. Optional gzip decompression with hard output limit (gzip bomb protection).
        let is_gzip = match parse_content_encoding(headers) {
            Ok(v) => v,
            Err(msg) => {
                return IngestResponse::error(StatusCode::BAD_REQUEST, "unsupported_encoding", msg);
            }
        };
        let max_bytes = self.config.max_bytes;
        let decoded_bytes = match tokio::task::spawn_blocking(
            move || -> Result<Vec<u8>, (StatusCode, &'static str, String)> {
                if is_gzip {
                    let decoder = GzDecoder::new(wire_body.as_ref());
                    let mut limited = decoder.take((max_bytes as u64).saturating_add(1));
                    let mut out = Vec::new();
                    limited.read_to_end(&mut out).map_err(|e| {
                        (
                            StatusCode::BAD_REQUEST,
                            "invalid_gzip",
                            format!("Invalid gzip payload: {e}"),
                        )
                    })?;
                    if out.len() > max_bytes {
                        return Err((
                            StatusCode::PAYLOAD_TOO_LARGE,
                            "payload_too_large",
                            format!("Decompressed bug report exceeds {max_bytes} byte limit."),
                        ));
                    }
                    Ok(out)
                } else {
                    if wire_body.len() > max_bytes {
                        return Err((
                            StatusCode::PAYLOAD_TOO_LARGE,
                            "payload_too_large",
                            format!("Bug report exceeds {max_bytes} byte limit."),
                        ));
                    }
                    Ok(wire_body.to_vec())
                }
            },
        )
        .await
        {
            Ok(Ok(b)) => b,
            Ok(Err((status, code, msg))) => return IngestResponse::error(status, code, msg),
            Err(e) => {
                return IngestResponse::error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    format!("Decompression task failed: {e}"),
                );
            }
        };

        let json_str = match String::from_utf8(decoded_bytes) {
            Ok(s) => s,
            Err(_) => {
                return IngestResponse::error(
                    StatusCode::BAD_REQUEST,
                    "invalid_utf8",
                    "Bug report payload must be valid UTF-8 JSON.",
                );
            }
        };

        // 4. Optional multiplayer authorization for server-side authoritative World enrichment.
        let snapshot_source = self.authorize_snapshot(headers).await;

        // 5. Parse, validate, optionally enrich, enforce disk quota, and atomically write.
        let config = self.config.clone();
        match tokio::task::spawn_blocking(move || {
            validate_enrich_and_store(&config, json_str, snapshot_source)
        })
        .await
        {
            Ok(Ok(resp)) => resp,
            Ok(Err(resp)) => resp,
            Err(e) => IngestResponse::error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                format!("Storage task failed: {e}"),
            ),
        }
    }

    async fn authorize_snapshot(&self, headers: &HeaderMap) -> Option<MatchSnapshotSource> {
        let match_id = headers
            .get(HEADER_MATCH_ID)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u32>().ok())
            .filter(|&id| id > 0)?;
        let reconnect_token = headers
            .get(HEADER_RECONNECT_TOKEN)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|&tok| tok > 0)?;

        let (reply, rx) = oneshot::channel();
        self.control_tx
            .send(ControlEvent::AuthorizeMatchSnapshot {
                match_id,
                reconnect_token,
                reply,
            })
            .ok()?;

        tokio::time::timeout(SNAPSHOT_AUTH_TIMEOUT, rx)
            .await
            .ok()?
            .ok()?
    }
}

fn effective_client_ip(peer_ip: IpAddr, headers: &HeaderMap, trust_proxy: bool) -> IpAddr {
    if trust_proxy || peer_ip.is_loopback() {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff.split(',').next() {
                if let Ok(ip) = first.trim().parse::<IpAddr>() {
                    return ip;
                }
            }
        }
    }
    peer_ip
}

fn parse_content_encoding(headers: &HeaderMap) -> Result<bool, String> {
    let Some(val) = headers.get(http::header::CONTENT_ENCODING) else {
        return Ok(false);
    };
    let s = val
        .to_str()
        .map_err(|_| "Invalid Content-Encoding header.".to_string())?
        .trim()
        .to_ascii_lowercase();
    match s.as_str() {
        "" | "identity" => Ok(false),
        "gzip" => Ok(true),
        other => Err(format!("Unsupported Content-Encoding '{other}'.")),
    }
}

fn validate_enrich_and_store(
    config: &BugReportConfig,
    json_str: String,
    snapshot_source: Option<MatchSnapshotSource>,
) -> Result<IngestResponse, IngestResponse> {
    let mut bundle = BugReportBundle::from_json(&json_str)
        .map_err(|err| IngestResponse::error(StatusCode::BAD_REQUEST, "invalid_bundle", err))?;

    if bundle.description.len() > MAX_DESCRIPTION_BYTES {
        return Err(IngestResponse::error(
            StatusCode::BAD_REQUEST,
            "description_too_long",
            format!("Description exceeds {MAX_DESCRIPTION_BYTES} byte limit."),
        ));
    }

    if let Some(png) = bundle
        .decode_screenshot_png_bytes()
        .map_err(|err| IngestResponse::error(StatusCode::BAD_REQUEST, "invalid_screenshot", err))?
    {
        if png.len() < PNG_MAGIC.len() || png[..PNG_MAGIC.len()] != PNG_MAGIC {
            return Err(IngestResponse::error(
                StatusCode::BAD_REQUEST,
                "invalid_screenshot",
                "Embedded screenshot_png_b64 is not a valid PNG image.",
            ));
        }
    }

    let mut enriched_server_state = false;
    if bundle.current_state_b64.trim().is_empty() {
        let mode_lower = bundle.mode.trim().to_ascii_lowercase();
        if mode_lower != "multiplayer" && mode_lower != "spectator" {
            return Err(IngestResponse::error(
                StatusCode::BAD_REQUEST,
                "missing_state",
                "Bug report is missing current_state_b64 snapshot.",
            ));
        }
        if let Some(source) = snapshot_source {
            let captured = {
                let guard = source.world.read().expect("world rwlock poisoned");
                guard
                    .as_ref()
                    .map(|world| (world.tick, world.to_checkpoint_bytes()))
            };
            if let Some((server_tick, Ok(cp_bytes))) = captured {
                let client_reported_tick = bundle.tick;
                bundle.current_state_b64 = encode_base64(&cp_bytes);
                bundle.tick = server_tick;
                if bundle.map_seed == 0 {
                    bundle.map_seed = source.settings.map_seed;
                }
                if bundle.map_width == 0 {
                    bundle.map_width = source.settings.map_width;
                }
                if bundle.map_height == 0 {
                    bundle.map_height = source.settings.map_height;
                }
                if bundle.initial_setup.player_count == 0 {
                    bundle.initial_setup.player_count = source.player_count;
                }
                if bundle.initial_setup.team_count == 0 {
                    bundle.initial_setup.team_count = source.settings.team_count;
                }
                if bundle.initial_setup.bot_profiles.is_empty() {
                    bundle.initial_setup.bot_profiles = source.bot_profiles;
                }
                bundle.initial_setup.map = source.map;
                if let Some(obj) = bundle.client_meta.as_object_mut() {
                    obj.insert(
                        "clientReportedTick".to_string(),
                        serde_json::json!(client_reported_tick),
                    );
                    obj.insert("serverEnriched".to_string(), serde_json::json!(true));
                }
                enriched_server_state = true;
            }
        }
    } else {
        let state_bytes = bundle
            .decode_current_state_bytes()
            .map_err(|err| IngestResponse::error(StatusCode::BAD_REQUEST, "invalid_state", err))?;
        let world = World::from_checkpoint_bytes(&state_bytes).map_err(|err| {
            IngestResponse::error(
                StatusCode::BAD_REQUEST,
                "invalid_state",
                format!("Invalid current_state_b64 checkpoint: {err}"),
            )
        })?;
        if world.tick != bundle.tick {
            return Err(IngestResponse::error(
                StatusCode::BAD_REQUEST,
                "tick_mismatch",
                format!(
                    "Bug report tick mismatch: metadata tick={} vs checkpoint tick={}",
                    bundle.tick, world.tick
                ),
            ));
        }
    }

    let output_json = if enriched_server_state {
        bundle.to_json_pretty().map_err(|err| {
            IngestResponse::error(StatusCode::INTERNAL_SERVER_ERROR, "serialize_error", err)
        })?
    } else {
        json_str
    };
    let output_bytes = output_json.as_bytes();

    fs::create_dir_all(&config.dir).map_err(|err| {
        IngestResponse::error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "storage_error",
            format!("Failed to create bug report directory: {err}"),
        )
    })?;

    // Check disk quota against existing `.oabug.json` files.
    let used_bytes = directory_bug_report_bytes(&config.dir);
    if used_bytes.saturating_add(output_bytes.len() as u64) > config.max_disk_bytes {
        eprintln!(
            "WARNING: Bug report disk quota reached ({} / {} bytes) in {:?}",
            used_bytes, config.max_disk_bytes, config.dir
        );
        return Err(IngestResponse::error(
            StatusCode::INSUFFICIENT_STORAGE,
            "disk_quota_exceeded",
            "Server bug report storage quota is full.",
        ));
    }

    let (received_at, file_ts) = format_utc_timestamps(SystemTime::now());
    let id = format!("{:08x}", rand::random::<u32>());
    let filename = format!("{file_ts}-tick-{}-{id}.oabug.json", bundle.tick);
    let final_path = config.dir.join(&filename);
    let tmp_path = config.dir.join(format!(".tmp-{id}"));

    if let Err(err) = write_file_atomic(&tmp_path, &final_path, output_bytes) {
        return Err(IngestResponse::error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "storage_error",
            format!("Failed to save bug report: {err}"),
        ));
    }

    let commit_display = bundle.git_commit.as_deref().unwrap_or("-");
    let desc_preview = truncate_single_line(&bundle.description, 80);
    println!(
        "Bug report uploaded: id={id} file={filename} mode={} tick={} commit={commit_display} bytes={} enriched={enriched_server_state} desc=\"{desc_preview}\"",
        bundle.mode,
        bundle.tick,
        output_bytes.len(),
    );

    let body = serde_json::to_string(&UploadSuccessBody {
        id,
        filename,
        size_bytes: output_bytes.len(),
        received_at,
        enriched_server_state,
    })
    .expect("UploadSuccessBody serialization is infallible");

    Ok(IngestResponse {
        status: StatusCode::CREATED,
        body,
        retry_after_secs: None,
    })
}

fn write_file_atomic(tmp_path: &Path, final_path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::File::create(tmp_path)?;
    if let Err(err) = file.write_all(bytes).and_then(|_| file.flush()) {
        let _ = fs::remove_file(tmp_path);
        return Err(err);
    }
    drop(file);
    if let Err(err) = fs::rename(tmp_path, final_path) {
        let _ = fs::remove_file(tmp_path);
        return Err(err);
    }
    Ok(())
}

fn directory_bug_report_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.ends_with(".oabug.json") {
                return None;
            }
            entry.metadata().ok().map(|m| m.len())
        })
        .sum()
}

fn truncate_single_line(s: &str, max_chars: usize) -> String {
    let flat: String = s
        .trim()
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' || c == '\t' {
                ' '
            } else {
                c
            }
        })
        .collect();
    if flat.chars().count() <= max_chars {
        flat
    } else {
        let mut out: String = flat.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Formats `time` as `(rfc3339_iso, filename_safe_iso)`, e.g.
/// `("2026-12-31T03:45:12Z", "2026-12-31T03-45-12Z")`.
fn format_utc_timestamps(time: SystemTime) -> (String, String) {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;
    let (year, month, day) = civil_from_days(days);
    let iso = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z");
    let file_ts = format!("{year:04}-{month:02}-{day:02}T{hour:02}-{minute:02}-{second:02}Z");
    (iso, file_ts)
}

/// Howard Hinnant's `civil_from_days`: converts days since 1970-01-01 to `(year, month, day)`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

/// Lists all `.oabug.json` files in `dir`, sorted newest-first by filename.
pub fn list_bug_reports(dir: &Path) -> Result<Vec<BugReportListEntry>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let read_dir =
        fs::read_dir(dir).map_err(|e| format!("failed to read directory {dir:?}: {e}"))?;
    let mut entries = Vec::new();
    for item in read_dir {
        let item = item.map_err(|e| format!("failed to read directory entry: {e}"))?;
        let path = item.path();
        let filename = item.file_name().to_string_lossy().into_owned();
        if !filename.ends_with(".oabug.json") {
            continue;
        }
        let size_bytes = item.metadata().map(|m| m.len()).unwrap_or(0);
        let (mode, tick, git_commit, description) = match fs::read_to_string(&path)
            .ok()
            .and_then(|s| BugReportBundle::from_json(&s).ok())
        {
            Some(bundle) => (
                bundle.mode,
                bundle.tick,
                bundle.git_commit,
                truncate_single_line(&bundle.description, 60),
            ),
            None => ("<invalid>".to_string(), 0, None, String::new()),
        };
        entries.push(BugReportListEntry {
            filename,
            size_bytes,
            mode,
            tick,
            git_commit,
            description,
        });
    }
    entries.sort_by(|a, b| b.filename.cmp(&a.filename));
    Ok(entries)
}
