//! A copy of the project's file, made beside the open project: every row as it is stored, into a new file, which is
//! then checked whole. The file itself is only read.

use std::path::Path;
use std::sync::Weak;

use super::Project;
use crate::store::{Store, StoreError};

/// Why a copy of the file was not made or is not good.
#[derive(Debug, thiserror::Error)]
pub enum CopyError {
    /// The project's file could not be read, or the copy not written or opened.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The copy was read and is not sound: what is wrong with it.
    #[error("the copy is not sound: {0}")]
    Unsound(String),
}

/// The file of an open project, ready to be copied on any thread. It holds the file only while it copies.
#[derive(Debug)]
pub struct FileCopy {
    store: Weak<Store>,
}

impl Project {
    /// The copying of this project's file.
    pub fn file_copy(&self) -> FileCopy {
        FileCopy { store: std::sync::Arc::downgrade(&self.store) }
    }
}

impl FileCopy {
    /// Copy what the file holds now into a new file at `to`, asking `stop` as it goes. Whether it was made: `false` when
    /// it was stopped or the project was closed. Nothing is left at `to` unless it was.
    ///
    /// # Errors
    /// There is a file at `to`, the project's file cannot be read, or the copy cannot be written.
    pub fn write(&self, to: &Path, stop: &dyn Fn() -> bool) -> Result<bool, CopyError> {
        let Some(from) = self.store.upgrade() else { return Ok(false) };
        let copy = Store::create(to)?;
        let made = (|| {
            let r = from.reader()?;
            let mut w = copy.writer()?;
            if w.copy_until(&r, None, stop)?.is_none() {
                return Ok(false);
            }
            // The file is let go of before the copy goes to the disk.
            drop((r, from));
            w.commit()?;
            Ok(true)
        })();
        drop(copy);
        if !matches!(made, Ok(true)) {
            let _ = ecad_store::disk::remove_file(to);
        }
        made
    }
}

/// Check the copy at `path` whole: every step, every snapshot, and that it opens.
///
/// # Errors
/// What is wrong with it.
pub fn check_copy(path: &Path) -> Result<(), CopyError> {
    let store = Store::open(path, false)?;
    let found = crate::verify::verify(&store);
    if !found.ok {
        return Err(CopyError::Unsound(found.lines.join("; ")));
    }
    let opened = Project::open(store, 0, "").map_err(|e| CopyError::Unsound(e.to_string()))?;
    opened.report.damage.map_or(Ok(()), |d| Err(CopyError::Unsound(d.detail)))
}
