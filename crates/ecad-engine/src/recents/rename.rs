//! A project that is not open gets another name: its file does, in the folder it is in. A project is called what its file is.
//!
//! # Semantics
//! - Nothing is ever replaced: a name that is taken is refused.
//! - The project's lock is held meanwhile, so one that is open anywhere keeps its name.
//! - A file with work kept beside it keeps its name too: the journal is found by the file's name.

use std::path::{Path, PathBuf};

use ecad_file::binding::{ENDING, PathError, normalize_with};
use ecad_file::journal;
use ecad_store::WriterLock;
use ecad_store::disk::{self, FileIdentity, LockAttempt};

/// Why a project kept its name.
#[derive(Debug, thiserror::Error)]
pub enum RenameError {
    /// It is no name for a file.
    #[error(transparent)]
    Name(#[from] PathError),
    /// A file cannot have this character in its name.
    #[error("a file name cannot have {0}")]
    Character(char),
    #[error("{} is there already", .0.display())]
    Taken(PathBuf),
    #[error("the file is not there")]
    Gone,
    /// A session has it open.
    #[error("the project is open")]
    Open,
    /// Work that is not in the file yet is kept beside it.
    #[error("work on the project is not in its file yet")]
    WorkKept,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Whether `a` and `b` are one file, as two spellings of a name are where letter case makes no difference.
fn one_file(a: &Path, b: &Path) -> bool {
    FileIdentity::at(a).ok().zip(FileIdentity::at(b).ok()).is_some_and(|(a, b)| a == b)
}

/// The path the project in `file` has once it is called `name`.
///
/// # Errors
/// [`RenameError::Name`], [`RenameError::Character`] or [`RenameError::Taken`].
pub fn renamed(file: &Path, name: &str) -> Result<PathBuf, RenameError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(PathError::Empty.into());
    }
    if let Some(c) = name.chars().find(|c| matches!(c, '/' | '\\' | ':' | '"' | '<' | '>' | '|' | '?' | '*') || c.is_control()) {
        return Err(RenameError::Character(c));
    }
    let to = PathBuf::from(normalize_with(&file.with_file_name(format!("{name}.{ENDING}")).to_string_lossy(), None)?);
    if to != file && disk::exists(&to) && !one_file(file, &to) {
        return Err(RenameError::Taken(to));
    }
    Ok(to)
}

/// Call the project in `file` `name`: the path its file has now.
///
/// # Errors
/// [`RenameError`]; the file keeps its name.
pub fn rename(file: &Path, name: &str) -> Result<PathBuf, RenameError> {
    let to = renamed(file, name)?;
    if to == file {
        return Ok(to);
    }
    if !disk::is_file(file) {
        return Err(RenameError::Gone);
    }
    let LockAttempt::Acquired { lock: _lock, .. } = WriterLock::try_acquire(file, "ecad home")? else { return Err(RenameError::Open) };
    if super::looks::work_in(&journal::beside(file)).is_some() {
        return Err(RenameError::WorkKept);
    }
    if disk::exists(&to) {
        // Only the letter case changes.
        disk::rename(file, &to)?;
        return Ok(to);
    }
    match disk::put_new(file, &to) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(RenameError::Taken(to)),
        moved => moved?,
    }
    if disk::exists(file) {
        // The old name did not go: one project never stays under two.
        disk::remove_file(&to)?;
        return Err(RenameError::Open);
    }
    Ok(to)
}
