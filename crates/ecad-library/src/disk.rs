//! A source folder on the disk, for the reader.

use std::io;
use std::path::{Path, PathBuf};

use ecad_store::disk::{self, Named};

use crate::source::{Entry, Folder, What};

/// A folder on the disk. Nothing outside it is listed or read, whatever its files are called or lead to.
#[derive(Debug)]
pub struct Disk {
    /// Without links in it.
    root: PathBuf,
}

impl Disk {
    /// The folder `folder`.
    ///
    /// # Errors
    /// It is not there, or is no folder.
    pub fn open(folder: &Path) -> io::Result<Disk> {
        let root = disk::without_links(folder)?;
        if disk::is_folder(&root) { Ok(Disk { root }) } else { Err(io::ErrorKind::NotADirectory.into()) }
    }

    /// Where `path` is, when that is in the folder.
    fn inside(&self, path: &str) -> io::Result<PathBuf> {
        let whole = path.split('/').filter(|n| !n.is_empty()).fold(self.root.clone(), |p, n| p.join(n));
        let whole = disk::without_links(&whole)?;
        if whole.starts_with(&self.root) { Ok(whole) } else { Err(io::Error::new(io::ErrorKind::PermissionDenied, "it is outside the folder")) }
    }
}

impl Folder for Disk {
    fn list(&self, folder: &str) -> io::Result<Vec<Entry>> {
        let one = |(name, is)| {
            let is = match is {
                Named::Folder => What::Folder,
                Named::File(size) => What::File(size),
                Named::Link => What::Link,
                Named::Other => What::Other,
            };
            Entry { name, is }
        };
        Ok(disk::names_in(&self.inside(folder)?)?.into_iter().map(one).collect())
    }

    fn read(&self, file: &str, most: u64) -> io::Result<Vec<u8>> {
        disk::read_up_to(&self.inside(file)?, most)
    }
}
