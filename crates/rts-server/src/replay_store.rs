//! Saves the replay of every match to a directory, and deletes old ones when the disk fills up.
//!
//! One thread compresses and writes all of them, so that a slow disk does not hold up the matches.
//! A replay is called `*.oareplay.part` until it is complete. Several servers may share a directory.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use zstd::stream::write::Encoder;

use crate::config::ReplayStorage;

const CHECK_DISK_EVERY: Duration = Duration::from_secs(30);
/// A running match writes every few seconds. A `.part` file this old is left over from a crash.
const PART_IS_STALE_AFTER: Duration = Duration::from_secs(3600);
/// More than this waiting to be written means that the disk cannot keep up.
const MAX_QUEUED_BYTES: usize = 32 << 20;
/// What compression may add to data that does not compress, and to finish the file.
const COMPRESSION_OVERHEAD: u64 = 16 << 10;

enum Event {
    Open {
        id: u64,
        name: String,
        stopped: Arc<AtomicBool>,
    },
    Write {
        id: u64,
        raw: Vec<u8>,
    },
    Finish {
        id: u64,
    },
}

/// Starts and owns the thread that writes.
pub(crate) struct ReplayStore {
    events: mpsc::Sender<Event>,
    queued: Arc<AtomicUsize>,
    thread: JoinHandle<()>,
    next_id: u64,
}

impl ReplayStore {
    pub fn start(storage: ReplayStorage) -> io::Result<Self> {
        fs::create_dir_all(&storage.dir)?;
        evict(&storage)?;
        let (events, rx) = mpsc::channel();
        let queued = Arc::new(AtomicUsize::new(0));
        let writer = Writer {
            storage,
            queued: Arc::clone(&queued),
            files: HashMap::new(),
            is_disk_full: false,
        };
        let thread = std::thread::Builder::new()
            .name("replays".into())
            .spawn(move || writer.run(&rx))?;
        Ok(Self {
            events,
            queued,
            thread,
            next_id: 0,
        })
    }

    /// Begins the replay of a match.
    pub fn open(&mut self, match_id: u32) -> ReplayFile {
        self.next_id += 1;
        let file = ReplayFile {
            id: self.next_id,
            events: self.events.clone(),
            queued: Arc::clone(&self.queued),
            stopped: Arc::default(),
        };
        let commit = crate::GIT_COMMIT.get(..12).unwrap_or(crate::GIT_COMMIT);
        let name = format!("{}-{commit}-{match_id}", utc_timestamp(SystemTime::now()));
        let _ = self.events.send(Event::Open {
            id: file.id,
            name,
            stopped: Arc::clone(&file.stopped),
        });
        file
    }

    /// Waits until everything is on disk. All [`ReplayFile`]s have to be gone.
    pub fn close(self) {
        drop(self.events);
        let _ = self.thread.join();
    }
}

/// The replay of one match. It is complete when this is dropped.
pub(crate) struct ReplayFile {
    id: u64,
    events: mpsc::Sender<Event>,
    queued: Arc<AtomicUsize>,
    stopped: Arc<AtomicBool>,
}

impl ReplayFile {
    /// Appends uncompressed data. Returns `false` if the replay takes no more, because it reached
    /// its maximum size or could not be written.
    pub fn write(&self, raw: Vec<u8>) -> bool {
        if self.stopped.load(Ordering::Relaxed) {
            return false;
        }
        let queued = self.queued.fetch_add(raw.len(), Ordering::Relaxed);
        if queued > MAX_QUEUED_BYTES {
            self.queued.fetch_sub(raw.len(), Ordering::Relaxed);
            eprintln!("Replays: the disk is too slow. The replay of a match ends early.");
            return false;
        }
        let id = self.id;
        self.events.send(Event::Write { id, raw }).is_ok()
    }
}

impl Drop for ReplayFile {
    fn drop(&mut self) {
        let _ = self.events.send(Event::Finish { id: self.id });
    }
}

struct Writer {
    storage: ReplayStorage,
    queued: Arc<AtomicUsize>,
    files: HashMap<u64, OpenFile>,
    is_disk_full: bool,
}

impl Writer {
    fn run(mut self, events: &mpsc::Receiver<Event>) {
        let mut last_check = Instant::now();
        loop {
            let wait = CHECK_DISK_EVERY.saturating_sub(last_check.elapsed());
            let mut finished = false;
            match events.recv_timeout(wait) {
                Ok(event) => finished = self.handle(event),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if finished || last_check.elapsed() >= CHECK_DISK_EVERY {
                self.check_disk();
                last_check = Instant::now();
            }
        }
    }

    /// Returns whether a replay is complete.
    fn handle(&mut self, event: Event) -> bool {
        match event {
            Event::Open { id, name, stopped } => {
                match OpenFile::create(&self.storage.dir, &name, Arc::clone(&stopped)) {
                    Ok(file) => {
                        self.files.insert(id, file);
                    }
                    Err(err) => {
                        stopped.store(true, Ordering::Relaxed);
                        eprintln!("Replays: cannot create {name}: {err}");
                    }
                }
                false
            }
            Event::Write { id, raw } => {
                self.queued.fetch_sub(raw.len(), Ordering::Relaxed);
                let Some(file) = self.files.get_mut(&id) else {
                    return false;
                };
                match file.write(&raw, self.storage.max_file_bytes) {
                    Ok(true) => false,
                    Ok(false) => {
                        println!("Replays: {} reached the maximum size.", file.path.display());
                        self.finish(id)
                    }
                    Err(err) => {
                        self.give_up(id, &err);
                        false
                    }
                }
            }
            Event::Finish { id } => self.finish(id),
        }
    }

    fn finish(&mut self, id: u64) -> bool {
        let Some(file) = self.files.remove(&id) else {
            return false;
        };
        file.stopped.store(true, Ordering::Relaxed);
        let (part, path) = (file.part, file.path);
        match file.encoder.finish().and_then(|_| fs::rename(&part, &path)) {
            Ok(()) => println!("Replays: saved {}", path.display()),
            Err(err) => {
                let _ = fs::remove_file(&part);
                eprintln!("Replays: cannot save {}: {err}", path.display());
            }
        }
        true
    }

    fn give_up(&mut self, id: u64, err: &io::Error) {
        if let Some(file) = self.files.remove(&id) {
            file.stopped.store(true, Ordering::Relaxed);
            let _ = fs::remove_file(&file.part);
            eprintln!("Replays: cannot write {}: {err}", file.part.display());
        }
    }

    fn check_disk(&mut self) {
        match evict(&self.storage) {
            Ok(is_full) => {
                if is_full && !self.is_disk_full {
                    eprintln!("Replays: the disk is nearly full, but no old replays are left.");
                }
                self.is_disk_full = is_full;
            }
            Err(err) => eprintln!("Replays: cannot delete old ones: {err}"),
        }
    }
}

struct OpenFile {
    part: PathBuf,
    path: PathBuf,
    encoder: Encoder<'static, Counter>,
    /// Uncompressed bytes of which the encoder may still hold some back.
    unflushed: u64,
    stopped: Arc<AtomicBool>,
}

impl OpenFile {
    fn create(dir: &Path, name: &str, stopped: Arc<AtomicBool>) -> io::Result<Self> {
        let part = dir.join(format!("{name}.oareplay.part"));
        let file = File::create_new(&part)?;
        let written = 0;
        Ok(Self {
            part,
            path: dir.join(format!("{name}.oareplay")),
            encoder: Encoder::new(Counter { file, written }, 3)?,
            unflushed: 0,
            stopped,
        })
    }

    /// Returns `false` without writing if the file could get larger than `max_bytes`.
    fn write(&mut self, raw: &[u8], max_bytes: u64) -> io::Result<bool> {
        let len = raw.len() as u64 + COMPRESSION_OVERHEAD;
        if self.encoder.get_ref().written + self.unflushed + len > max_bytes {
            self.encoder.flush()?;
            self.unflushed = 0;
            if self.encoder.get_ref().written + len > max_bytes {
                return Ok(false);
            }
        }
        self.encoder.write_all(raw)?;
        self.unflushed += raw.len() as u64;
        Ok(true)
    }
}

struct Counter {
    file: File,
    written: u64,
}

impl Write for Counter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.file.write(buf)?;
        self.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Deletes the oldest replays until enough of the disk is free. Returns whether that failed
/// because none are left.
fn evict(storage: &ReplayStorage) -> io::Result<bool> {
    let (free, total) = disk_space(&storage.dir)?;
    let wanted = (u128::from(total) * u128::from(storage.min_free_percent) / 100) as u64;
    evict_bytes(&storage.dir, wanted.saturating_sub(free))
}

/// Goes by the sizes of the files, as the disk may take a moment to report the space as free.
fn evict_bytes(dir: &Path, mut missing: u64) -> io::Result<bool> {
    if missing == 0 {
        return Ok(false);
    }
    let now = SystemTime::now();
    let mut replays = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let is_part = name.ends_with(".oareplay.part");
        if !is_part && !name.ends_with(".oareplay") {
            continue;
        }
        // Another server may have deleted it just now.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let modified = metadata.modified()?;
        let age = now.duration_since(modified).unwrap_or_default();
        if metadata.is_file() && (!is_part || age > PART_IS_STALE_AFTER) {
            replays.push((modified, entry.path(), metadata.len()));
        }
    }
    replays.sort();
    for (_, path, size) in replays {
        match fs::remove_file(&path) {
            Ok(()) => println!("Replays: deleted {} to free space", path.display()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                eprintln!("Replays: cannot delete {}: {err}", path.display());
                continue;
            }
        }
        missing = missing.saturating_sub(size);
        if missing == 0 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Bytes that are free for this user, and the size of the whole disk.
#[cfg(unix)]
fn disk_space(dir: &Path) -> io::Result<(u64, u64)> {
    let stat = rustix::fs::statvfs(dir)?;
    Ok((stat.f_bavail * stat.f_frsize, stat.f_blocks * stat.f_frsize))
}

#[cfg(not(unix))]
fn disk_space(_: &Path) -> io::Result<(u64, u64)> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "cannot tell how full the disk is on this system",
    ))
}

/// Like `20261225T035617Z`.
fn utc_timestamp(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (days, secs) = (secs / 86400, secs % 86400);
    // Civil date from days, by Howard Hinnant. Years begin in March, so that leap days come last.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    format!("{year:04}{month:02}{day:02}T{h:02}{m:02}{s:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = format!("oa-replays-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn add(&self, name: &str, size: usize, age_secs: u64) {
            let path = self.0.join(name);
            fs::write(&path, vec![0; size]).unwrap();
            let time = SystemTime::now() - Duration::from_secs(age_secs);
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(time)
                .unwrap();
        }

        fn names(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).unwrap();
            let mut names: Vec<String> = entries
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_oldest_replays_go_first_and_nothing_else_goes() {
        let dir = TempDir::new("evict");
        dir.add("a.oareplay", 100, 10);
        dir.add("b.oareplay", 100, 30);
        dir.add("c.oareplay", 100, 20);
        dir.add("crashed.oareplay.part", 100, 7200);
        dir.add("running.oareplay.part", 100, 60);
        dir.add("notes.txt", 100, 9999);

        assert!(!evict_bytes(&dir.0, 0).unwrap());
        assert_eq!(dir.names().len(), 6);
        // The crashed one and b.
        assert!(!evict_bytes(&dir.0, 150).unwrap());
        let left = [
            "a.oareplay",
            "c.oareplay",
            "notes.txt",
            "running.oareplay.part",
        ];
        assert_eq!(dir.names(), left);
        assert!(evict_bytes(&dir.0, 1000).unwrap(), "not enough to delete");
        assert_eq!(dir.names(), ["notes.txt", "running.oareplay.part"]);
    }

    #[test]
    fn a_replay_ends_before_it_gets_too_large() {
        let dir = TempDir::new("limit");
        let max_file_bytes = 200_000;
        let mut store = ReplayStore::start(ReplayStorage {
            dir: dir.0.clone(),
            max_file_bytes,
            min_free_percent: 0,
        })
        .unwrap();
        // One that does not compress, and next to it a small one that does.
        let (large, small) = (store.open(1), store.open(2));
        assert!(small.write(vec![7; 1000]));
        let mut data = Vec::new();
        let mut accepted = 0;
        for _ in 0..1000 {
            let chunk: Vec<u8> = (0..1000).map(|_| rand::random()).collect();
            data.extend_from_slice(&chunk);
            if !large.write(chunk) {
                break;
            }
            accepted += 1;
            std::thread::sleep(Duration::from_micros(200));
        }
        assert!(accepted < 1000, "the match hears that it can stop");
        drop((large, small));
        store.close();

        let names = dir.names();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names[0].ends_with("-1.oareplay") && names[1].ends_with("-2.oareplay"));
        let saved = fs::read(dir.0.join(&names[0])).unwrap();
        assert!(saved.len() as u64 <= max_file_bytes);
        assert!(saved.len() as u64 > max_file_bytes * 8 / 10);
        let decoded = zstd::stream::decode_all(&saved[..]).unwrap();
        assert!(data.starts_with(&decoded) && decoded.len().is_multiple_of(1000));
        let small = fs::read(dir.0.join(&names[1])).unwrap();
        assert_eq!(zstd::stream::decode_all(&small[..]).unwrap(), vec![7; 1000]);
    }

    #[test]
    fn timestamps_are_calendar_dates() {
        let at = |secs| utc_timestamp(UNIX_EPOCH + Duration::from_secs(secs));
        assert_eq!(at(0), "19700101T000000Z");
        assert_eq!(at(951_782_400), "20000229T000000Z");
        assert_eq!(at(1_798_171_177), "20261225T035937Z");
        assert_eq!(at(1_798_761_599), "20261231T235959Z");
    }
}
