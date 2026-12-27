//! A folder in the system's temporary folder for files another program is given to read: only this person can open it, and it
//! is removed with what is in it when it is dropped, unless that program may still be reading.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The folder, removed on drop unless [`Self::keep`] was called.
#[derive(Debug)]
pub struct TemporaryFolder {
    at: PathBuf,
    stays: bool,
}

impl TemporaryFolder {
    /// A new folder whose name starts with `prefix`; folders of that prefix kept for longer than `kept` are removed first.
    ///
    /// # Errors
    /// The folder could not be made. One of that name that is there already is not taken: it may be somebody else's.
    pub fn new(prefix: &str, kept: Duration) -> io::Result<TemporaryFolder> {
        let temporary = std::env::temp_dir();
        tidy(&temporary, prefix, kept);
        let at = temporary.join(format!("{prefix}{}", crate::disk::unique()));
        let make = std::fs::DirBuilder::new();
        #[cfg(unix)]
        let make = {
            let mut own = make;
            std::os::unix::fs::DirBuilderExt::mode(&mut own, 0o700);
            own
        };
        make.create(&at)?;
        Ok(TemporaryFolder { at, stays: false })
    }

    /// Write `bytes` as a new file `name` in it: the file.
    ///
    /// # Errors
    /// The file is there already or could not be written.
    pub fn write(&self, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        let file = self.at.join(name);
        crate::disk::write_new_file(&file, bytes)?;
        Ok(file)
    }

    /// Leave it, for a program that may still be reading.
    pub fn keep(&mut self) {
        self.stays = true;
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        if !self.stays {
            let _ = std::fs::remove_dir_all(&self.at);
        }
    }
}

/// Remove the kept folders of `prefix` older than `kept` from `temporary`. One that can't be removed is left.
fn tidy(temporary: &Path, prefix: &str, kept: Duration) {
    let Ok(all) = std::fs::read_dir(temporary) else { return };
    for e in all.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(prefix)) {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > kept);
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_with_its_files_unless_kept_and_a_kept_one_goes_later() {
        let prefix = format!("ecad-store-test-{}-", crate::disk::unique());
        let hour = Duration::from_secs(3600);
        let f = TemporaryFolder::new(&prefix, hour).unwrap();
        let file = f.write("a.pdf", b"a").unwrap();
        assert!(file.is_file() && f.write("a.pdf", b"b").is_err());
        drop(f);
        assert!(!file.exists());

        let mut f = TemporaryFolder::new(&prefix, hour).unwrap();
        let file = f.write("a.pdf", b"a").unwrap();
        f.keep();
        drop(f);
        drop(TemporaryFolder::new(&prefix, hour).unwrap());
        assert!(file.is_file(), "still young");
        std::thread::sleep(Duration::from_millis(20));
        drop(TemporaryFolder::new(&prefix, Duration::from_millis(1)).unwrap());
        assert!(!file.exists());
    }
}
