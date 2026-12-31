//! Writing a file whole or not at all, through `craft-atomic`.
//!
//! # Semantics
//! - The old file stays as it was until the new one is complete, also when the program or the computer stops.
//! - A link stays a link: the file it leads to is replaced.
//! - The folders in force ([`crate::file_access`]) are asked first.

use std::io::{Error, Result};
use std::path::Path;

/// Writes `bytes` to `path`, and makes the folders above it that are missing.
///
/// # Errors
/// `path` is outside the folders in force; the file system's; a folder that can't be made is named.
pub fn write_atomic_making_folders(path: &Path, bytes: &[u8]) -> Result<()> {
    crate::file_access::check_write(path).map_err(|e| Error::new(std::io::ErrorKind::PermissionDenied, e.to_string()))?;
    let there = std::fs::symlink_metadata(path).is_ok();
    if let Some(folder) = path.parent().filter(|f| !there && !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(|e| Error::new(e.kind(), format!("the folder {} could not be created: {e}", folder.display())))?;
    }
    craft_atomic::atomic_write(path, bytes)
}
