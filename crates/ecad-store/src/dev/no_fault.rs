//! The product's drives have no simulated faults: what `dev::drive` answers for a path that is on none.

use std::fs::File;
use std::io::Result;
use std::path::Path;

use redb::backends::FileBackend;

#[derive(Debug)]
pub(crate) struct Handle;

impl Handle {
    pub(crate) fn on(_: &Path) -> Self {
        Self
    }

    pub(crate) fn alive(&self) -> Result<()> {
        Ok(())
    }

    pub(crate) fn flushes(&self) {}

    pub(crate) fn writes(&self) {}

    pub(crate) fn lets_go(&self) {}

    pub(crate) fn locks(&self, _: &File) {}
}

pub(crate) fn has(_: &Path) -> bool {
    false
}

pub(crate) fn reach(_: &Path) -> Result<()> {
    Ok(())
}

pub(crate) fn folder_flush(_: &Path) -> Result<()> {
    Ok(())
}

pub(crate) fn file_flush(_: &Path) -> Result<()> {
    Ok(())
}

pub(crate) fn storage(_: &Path, file: File) -> Result<std::result::Result<FileBackend, File>> {
    Ok(Err(file))
}
