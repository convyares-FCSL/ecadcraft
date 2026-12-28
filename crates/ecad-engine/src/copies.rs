//! The daily copies of a project's file: one for each of the last days it was opened, in a folder of ECAD's own on
//! this computer.
//!
//! # Semantics
//! - Each project file has a folder of its own there, found by the file's path. Its [`LIST`] names the file and the
//!   copies ECAD wrote, in the order it wrote them. That order says which is the oldest, never the dates: a clock that
//!   is put back does not make a new copy the first to go.
//! - A copy is written under another name, checked whole, and only then takes its place; the oldest goes after that.
//! - **Only what the list names is ever deleted**, and only in that folder. A file ECAD did not write stays, whatever its
//!   name.
//! - The project's own file is only read ([`ecad_file::project::FileCopy`]).
//!
//! Beside the open project it runs as [`crate::project`]'s job; nothing waits for it.

use std::path::{Path, PathBuf};

use ecad_file::binding::ENDING;
use ecad_file::project::{CopyError, FileCopy, check_copy};
use ecad_store::WriterLock;
use ecad_store::disk::{self, LockAttempt};
use serde::{Deserialize, Serialize};

/// The file in a project's folder of copies that lists them.
pub const LIST: &str = "copies.json";
/// The list's `format`.
const FORMAT: &str = "ecad-copies/1";
/// How a day is written.
const DATE: &str = "%Y-%m-%d";
/// The name a copy has until it is checked.
const UNCHECKED: &str = "unchecked.part";
/// The largest list read.
const MAX_LIST: u64 = 64 * 1024;
/// The letters of the project file's name in its folder's name.
const NAMED: usize = 60;
/// How many days' copies are kept unless the person chose another number.
pub const DAYS: u16 = 7;

/// Where a project's copies go, how many are kept, and today's date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Daily {
    /// The folder of all projects' copies.
    pub folder: PathBuf,
    pub keep: u16,
    /// `YYYY-MM-DD`, as the computer's clock says.
    pub day: String,
}

/// One copy of a project's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyCopy {
    pub path: PathBuf,
    /// The day it was made, `YYYY-MM-DD`.
    pub day: String,
}

/// What came of a day's copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Made,
    /// Today's is there, or another session is making it.
    NotNeeded,
    /// The file was wanted for something else; it can be made later.
    Stopped,
}

/// Why a day's copy could not be made.
#[derive(Debug, thiserror::Error)]
pub(crate) enum DailyError {
    #[error("the computer's date is not one ECAD can use ({0})")]
    Date(String),
    #[error("{folder}: {error}")]
    Folder { folder: String, error: std::io::Error },
    #[error("{0} is there and is not a copy ECAD made")]
    NotOurs(String),
    #[error("the list of the copies: {0}")]
    List(#[from] serde_json::Error),
    #[error(transparent)]
    Copy(#[from] CopyError),
    #[error("{0}")]
    Job(crate::background::JobFailed),
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct List {
    format: String,
    /// The project file these are copies of.
    file: PathBuf,
    /// The days with a copy, in the order the copies were made.
    days: Vec<String>,
}

/// The local date of `ms` since the epoch, `YYYY-MM-DD`.
#[must_use]
pub fn day_of(ms: u64) -> String {
    crate::history::full_time(Some(ms)).split(' ').next().unwrap_or_default().to_string()
}

/// The name of the copy of `day`.
fn name(day: &str) -> String {
    format!("{day}.{ENDING}")
}

/// Whether `day` is written `YYYY-MM-DD`: nothing else in a list becomes part of a path.
fn is_day(day: &str) -> bool {
    chrono::NaiveDate::parse_from_str(day, DATE).is_ok_and(|d| d.format(DATE).to_string() == day)
}

/// The folder in `all` for the copies of `file`.
fn folder_of(all: &Path, file: &Path) -> PathBuf {
    let stem: String = file.file_stem().unwrap_or_default().to_string_lossy().chars().take(NAMED).collect();
    all.join(format!("{stem}-{:08x}", ecad_file::crc32c(disk::path_key(file).as_bytes())))
}

/// The list in `folder` for `file`: empty when there is none or it cannot be used. Copies that are gone are left out.
fn read_list(folder: &Path, file: &Path) -> Vec<String> {
    let Ok(bytes) = disk::read_all(&folder.join(LIST), MAX_LIST) else { return Vec::new() };
    let Ok(list) = serde_json::from_slice::<List>(&bytes) else { return Vec::new() };
    if list.format != FORMAT || disk::path_key(&list.file) != disk::path_key(file) {
        return Vec::new();
    }
    list.days.into_iter().filter(|d| is_day(d) && disk::is_file(&folder.join(name(d)))).collect()
}

fn write_list(folder: &Path, file: &Path, days: &[String]) -> Result<(), DailyError> {
    let list = List { format: FORMAT.into(), file: file.to_path_buf(), days: days.to_vec() };
    let text = serde_json::to_vec_pretty(&list)?;
    disk::write_replacing(&folder.join(LIST), &text).map_err(|e| in_folder(folder, e))
}

fn in_folder(folder: &Path, error: std::io::Error) -> DailyError {
    DailyError::Folder { folder: folder.display().to_string(), error }
}

/// The copies of `file` in `all`, the newest first.
#[must_use]
pub fn copies_of(all: &Path, file: &Path) -> Vec<DailyCopy> {
    let folder = folder_of(all, file);
    read_list(&folder, file).into_iter().rev().map(|day| DailyCopy { path: folder.join(name(&day)), day }).collect()
}

/// Make today's copy of `file` unless there is one, then let the oldest go beyond the number kept. `let_go` is called
/// once the project's file is no longer read.
///
/// # Errors
/// Why it could not be made. The copies there were are then as they were.
pub(crate) fn make(daily: &Daily, file: &Path, from: &FileCopy, stop: &dyn Fn() -> bool, let_go: impl FnOnce()) -> Result<Outcome, DailyError> {
    let folder = folder_of(&daily.folder, file);
    if !is_day(&daily.day) {
        return Err(DailyError::Date(daily.day.clone()));
    }
    if read_list(&folder, file).contains(&daily.day) {
        return Ok(Outcome::NotNeeded);
    }
    let said = |e: std::io::Error| in_folder(&folder, e);
    disk::create_dir_all(&folder).map_err(said)?;
    let _lock = match WriterLock::try_acquire(&folder.join(LIST), &ecad_file::disk::holder_record("ecad daily copy")).map_err(said)? {
        LockAttempt::Acquired { lock, .. } => lock,
        LockAttempt::HeldByOther { .. } => return Ok(Outcome::NotNeeded),
    };
    let mut days = read_list(&folder, file);
    let target = folder.join(name(&daily.day));
    if days.contains(&daily.day) {
        return Ok(Outcome::NotNeeded);
    }
    if disk::exists(&target) {
        return Err(DailyError::NotOurs(target.display().to_string()));
    }
    let unchecked = folder.join(UNCHECKED);
    if disk::exists(&unchecked) {
        disk::remove_file(&unchecked).map_err(said)?;
    }
    let written = from.write(&unchecked, stop);
    let_go();
    if !written? {
        return Ok(Outcome::Stopped);
    }
    let placed = check_copy(&unchecked).map_err(DailyError::from).and_then(|()| {
        // Listed before it has its name, so that no copy is ever there that the list does not know.
        days.push(daily.day.clone());
        write_list(&folder, file, &days)?;
        disk::replace(&unchecked, &target).map_err(said)
    });
    if let Err(e) = placed {
        let _ = disk::remove_file(&unchecked);
        return Err(e);
    }
    // Best effort: the copy is there, and one that cannot be deleted now goes another day.
    let over = days.len().saturating_sub(usize::from(daily.keep.max(1)));
    let gone: Vec<String> = days.iter().take(over).filter(|d| disk::remove_file(&folder.join(name(d))).is_ok()).cloned().collect();
    if !gone.is_empty() {
        days.retain(|d| !gone.contains(d));
        let _ = write_list(&folder, file, &days);
    }
    Ok(Outcome::Made)
}

/// Put `copy` of `file` in a new file and return its path: beside `file`, or in `other` when that folder cannot be
/// written. `named` gives the new file's name without its ending for a number: 1, then 2, 3 … while the name is taken.
/// No file is ever replaced.
///
/// # Errors
/// The copy cannot be read, or neither folder can be written.
pub fn open_as_new(copy: &DailyCopy, file: &Path, other: Option<&Path>, named: impl Fn(u32) -> String) -> std::io::Result<PathBuf> {
    let bytes = disk::read(&copy.path)?;
    let new_in = |folder: &Path| {
        for n in 1..=MOST_SAME_NAMES {
            let path = folder.join(format!("{}.{ENDING}", named(n)));
            match disk::write_new_file(&path, &bytes) {
                Ok(()) => return Ok(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists))
    };
    let beside = new_in(&disk::parent_dir(file));
    match (beside, other) {
        (Err(_), Some(other)) => {
            disk::create_dir_all(other)?;
            new_in(other)
        }
        (made, _) => made,
    }
}

/// The names tried before giving up on a folder.
const MOST_SAME_NAMES: u32 = 999;
