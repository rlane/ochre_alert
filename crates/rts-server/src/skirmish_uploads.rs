//! Takes the recordings of skirmishes that clients upload, has them checked, and keeps the replays
//! of those that are real.
//!
//! One is checked at a time, because it takes seconds of processor time that matches may need.
//! Clients that come while too many are waiting are sent away.

use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime};

use rts_proto::ServerLobbyMsg;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::config::{ReplayStorage, SkirmishUploads};
use crate::core::ServerCore;
use crate::replay_store::{evict, free_disk_space, utc_timestamp};

const MAX_WAITING: usize = 8;
/// How many of the last recordings are remembered, in order to refuse them if they come again.
const REMEMBERED: usize = 1024;
/// The process also limits its processor time, but may get little of it while matches run.
const MAX_CHECK_TIME: Duration = Duration::from_secs(900);
/// Exit status of `check-skirmish` for a recording that is not real. It prints the reason.
pub const INVALID_RECORDING_STATUS: i32 = 3;

struct Upload {
    conn_id: u64,
    recording: Vec<u8>,
}

/// What came of an upload.
enum Verdict {
    Saved(PathBuf),
    /// The recording is not real.
    Invalid(String),
    /// It is not the fault of the recording, as far as the server can tell.
    Failed(String),
}

pub(crate) struct CheckedUpload {
    conn_id: u64,
    recording_bytes: usize,
    check_duration: Duration,
    verdict: Verdict,
}

/// The uploads that wait, and the one that is being checked.
pub(crate) struct UploadQueue {
    config: SkirmishUploads,
    waiting: VecDeque<Upload>,
    /// Who sent the one that is being checked.
    checking: Option<u64>,
    hasher: RandomState,
    seen: VecDeque<u64>,
    done: mpsc::UnboundedSender<CheckedUpload>,
}

impl UploadQueue {
    /// Verdicts arrive at `done`.
    pub fn new(
        config: SkirmishUploads,
        done: mpsc::UnboundedSender<CheckedUpload>,
    ) -> io::Result<Self> {
        std::fs::create_dir_all(&config.storage.dir)?;
        // Fails here if this system cannot tell.
        free_disk_space(&config.storage.dir)?;
        Ok(Self {
            config,
            waiting: VecDeque::new(),
            checking: None,
            hasher: RandomState::new(),
            seen: VecDeque::new(),
            done,
        })
    }

    pub fn is_idle(&self) -> bool {
        self.checking.is_none() && self.waiting.is_empty()
    }

    /// Returns why the server does not want it, if so.
    fn add(&mut self, upload: Upload) -> Result<(), &'static str> {
        let conn_id = upload.conn_id;
        if self.checking == Some(conn_id) || self.waiting.iter().any(|u| u.conn_id == conn_id) {
            return Err("your last replay is still being checked");
        }
        let hash = self.hasher.hash_one(&upload.recording);
        if self.seen.contains(&hash) {
            return Err("the server has this replay already");
        }
        if self.waiting.len() >= MAX_WAITING {
            return Err("the server is busy");
        }
        if self.seen.len() >= REMEMBERED {
            self.seen.pop_front();
        }
        self.seen.push_back(hash);
        self.waiting.push_back(upload);
        self.check_next();
        Ok(())
    }

    fn check_next(&mut self) {
        if self.checking.is_some() {
            return;
        }
        let Some(Upload { conn_id, recording }) = self.waiting.pop_front() else {
            return;
        };
        self.checking = Some(conn_id);
        let config = self.config.clone();
        let done = self.done.clone();
        let recording_bytes = recording.len();
        let started = Instant::now();
        tokio::spawn(async move {
            let verdict = check(&config, &recording)
                .await
                .unwrap_or_else(|err| Verdict::Failed(err.to_string()));
            let check_duration = started.elapsed();
            // Fails if the server has shut down.
            let _ = done.send(CheckedUpload {
                conn_id,
                recording_bytes,
                check_duration,
                verdict,
            });
        });
    }
}

/// Has another process check `recording`, and keeps the replay it makes.
async fn check(config: &SkirmishUploads, recording: &[u8]) -> io::Result<Verdict> {
    let ReplayStorage {
        dir,
        max_file_bytes,
        min_free_bytes,
        ..
    } = &config.storage;
    if free_disk_space(dir)? < *min_free_bytes {
        return Err(io::Error::other("the disk is full"));
    }
    let commit = crate::GIT_COMMIT.get(..12).unwrap_or(crate::GIT_COMMIT);
    let time = utc_timestamp(SystemTime::now());
    let name = format!("{time}-{commit}-{:08x}", rand::random::<u32>());
    let part = dir.join(format!("{name}.oareplay.part"));

    let result = run_checker(config, recording, &part, *max_file_bytes).await;
    if !matches!(result, Ok(None)) {
        let _ = std::fs::remove_file(&part);
    }
    if let Some(verdict) = result? {
        return Ok(verdict);
    }
    let path = dir.join(format!("{name}.oareplay"));
    std::fs::rename(&part, &path)?;
    let storage = config.storage.clone();
    if let Ok(Err(err)) = tokio::task::spawn_blocking(move || evict(&storage)).await {
        eprintln!("Skirmish replays: cannot delete old ones: {err}");
    }
    Ok(Verdict::Saved(path))
}

/// Returns `None` if the recording is real, and its replay is in `part`.
async fn run_checker(
    config: &SkirmishUploads,
    recording: &[u8],
    part: &PathBuf,
    max_file_bytes: u64,
) -> io::Result<Option<Verdict>> {
    let mut checker = Command::new(&config.program)
        .args(["replay", "check-skirmish", "--out"])
        .arg(part)
        .arg("--max-bytes")
        .arg(max_file_bytes.to_string())
        // Leave the other processors to the matches.
        .env("RAYON_NUM_THREADS", "1")
        .env("TOKIO_WORKER_THREADS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = checker.stdin.take().expect("stdin is piped");
    // Fails if the process ended early. Its exit status says why.
    let _ = stdin.write_all(recording).await;
    drop(stdin);
    let Ok(output) = tokio::time::timeout(MAX_CHECK_TIME, checker.wait_with_output()).await else {
        return Ok(Some(Verdict::Failed("checking took too long".into())));
    };
    let output = output?;
    Ok(match output.status.code() {
        Some(0) => None,
        Some(INVALID_RECORDING_STATUS) => {
            let reason = String::from_utf8_lossy(&output.stdout).trim().to_string();
            Some(Verdict::Invalid(reason))
        }
        // It crashed, or exceeded its limits.
        _ => Some(Verdict::Failed(format!(
            "checking ended with {}",
            output.status
        ))),
    })
}

impl ServerCore {
    pub(crate) fn handle_skirmish_upload(&mut self, conn_id: u64, recording: Vec<u8>) {
        let result = match &mut self.uploads {
            Some(uploads) => uploads.add(Upload { conn_id, recording }),
            None => Err("this server takes no replays"),
        };
        if let Err(reason) = result {
            self.send_upload_result(conn_id, false, reason);
        }
    }

    pub(crate) fn finish_skirmish_upload(&mut self, checked: CheckedUpload) {
        let CheckedUpload {
            conn_id,
            recording_bytes,
            check_duration,
            verdict,
        } = checked;
        let uploads = self.uploads.as_mut().expect("only the queue checks");
        uploads.checking = None;
        uploads.check_next();
        match verdict {
            Verdict::Saved(path) => {
                println!("Skirmish replays: saved {}", path.display());
                self.stats
                    .log_skirmish_upload("saved", recording_bytes, check_duration);
                self.shared.metrics().skirmish_replays_saved += 1;
                self.send_upload_result(conn_id, true, "");
            }
            Verdict::Invalid(reason) => {
                println!("Skirmish replays: refused one: {reason}");
                self.stats
                    .log_skirmish_upload("invalid", recording_bytes, check_duration);
                self.shared.metrics().skirmish_replays_refused += 1;
                self.send_upload_result(conn_id, false, &reason);
            }
            Verdict::Failed(reason) => {
                eprintln!("Skirmish replays: cannot check one: {reason}");
                self.stats
                    .log_skirmish_upload("failed", recording_bytes, check_duration);
                self.shared.metrics().skirmish_replays_refused += 1;
                self.send_upload_result(conn_id, false, "the server could not check this replay");
            }
        }
    }

    /// The client may be gone already.
    fn send_upload_result(&self, conn_id: u64, accepted: bool, reason: &str) {
        let reason = reason.to_string();
        self.send_lobby(
            conn_id,
            &ServerLobbyMsg::SkirmishReplayResult { accepted, reason },
        );
    }
}
