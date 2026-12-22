//! Reads a Quicken 2017 for Mac file (Core Data store, ModelBundle 22) without ever writing to it:
//! `staging` loads every table as found, `map` turns it into accounts, transactions, categories and schedules,
//! `report` checks the result. `.scratch/full-app/qmac-reader.md`; `docs/research/05-quicken-2017-app.md`.

pub mod fixture;
pub mod map;
pub mod report;
pub mod rrule;
pub mod staging;

use std::path::{Path, PathBuf};

pub use map::{Account, Kind, Line, Quicken, Schedule, Status, Txn};
pub use report::Report;
pub use staging::Staging;

#[derive(Debug, PartialEq)]
pub enum ReadError {
    /// No such file, or a bundle without its `data` file.
    Missing,
    /// SQLite, but not a Quicken store; or not SQLite at all, which is what a password-protected file looks like.
    NotQuicken,
    Unreadable(String),
}

/// The store inside a `.quicken2017` bundle (or a backup), or the path itself when it is the store. Quicken names it
/// `data`; a closed file is reported to hold it as `catalog` instead (`docs/research/02-data-format.md`).
pub fn data_file(path: &Path) -> Result<PathBuf, ReadError> {
    if path.is_dir() {
        return ["data", "catalog"].iter().map(|n| path.join(n)).find(|p| p.is_file()).ok_or(ReadError::Missing);
    }
    if path.is_file() {
        Ok(path.to_path_buf())
    } else {
        Err(ReadError::Missing)
    }
}

/// Reads the file at `path` (a bundle or its store). Only a private copy is opened: the store and any `-wal` beside
/// it are copied first, so the user's file is never opened by SQLite, let alone written.
pub fn read(path: &Path) -> Result<(Quicken, Report), ReadError> {
    let data = data_file(path)?;
    let copy = Copy::new()?;
    let store = copy.0.join("data");
    std::fs::copy(&data, &store).map_err(|e| ReadError::Unreadable(e.to_string()))?;
    let mut wal = data.clone().into_os_string();
    wal.push("-wal");
    if Path::new(&wal).is_file() {
        std::fs::copy(&wal, copy.0.join("data-wal")).map_err(|e| ReadError::Unreadable(e.to_string()))?;
    }
    let st = Staging::open_copy(&store)?;
    let (q, seen) = map::map(&st);
    let report = report::validate(&q, seen);
    Ok((q, report))
}

/// Removes copies left behind by a read that never finished (the app was killed or crashed), so no plain copy of
/// the user's Quicken file stays in the temp folder. A copy made by this process is left alone, and so is one less
/// than an hour old, which may be a read still running in another process (a read takes seconds).
pub fn sweep() {
    let mine = format!("{PREFIX}{}-", std::process::id());
    let Ok(dir) = std::fs::read_dir(std::env::temp_dir()) else { return };
    let old = |e: &std::fs::DirEntry| {
        e.metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > std::time::Duration::from_secs(3600))
    };
    for e in dir.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(PREFIX) && !name.starts_with(&mine) && old(&e) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

const PREFIX: &str = "openquickledger-quicken-";

/// A private folder for the copy, removed when the read ends.
struct Copy(PathBuf);

impl Copy {
    fn new() -> Result<Copy, ReadError> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let stamp =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("{PREFIX}{}-{stamp}-{n}", std::process::id()));
        std::fs::create_dir(&dir).map_err(|e| ReadError::Unreadable(e.to_string()))?;
        Ok(Copy(dir))
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
