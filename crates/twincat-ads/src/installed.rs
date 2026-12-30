//! Where TwinCAT is installed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use windows_registry::LOCAL_MACHINE;

use crate::NotFound;
use crate::dll::Dll;

const KEY: &str = r"SOFTWARE\WOW6432Node\Beckhoff\TwinCAT3";
const VALUE: &str = "TwinCATDir";
const ENTRY: &str = r"HKLM\SOFTWARE\WOW6432Node\Beckhoff\TwinCAT3, TwinCATDir";

/// Loads the library from the folder TwinCAT's entry names. Only an administrator can change the entry.
pub(crate) fn library() -> Result<Arc<Dll>, NotFound> {
    let folder = LOCAL_MACHINE.open(KEY).and_then(|key| key.get_string(VALUE)).map_err(|_| NotFound::NoEntry(ENTRY))?;
    let path = library_in(Path::new(&folder)).ok_or(NotFound::NoEntry(ENTRY))?;
    Dll::load(&path).ok_or(NotFound::NoLibrary(path))
}

/// The library for a program of 64 bits. `None`: the folder is not a full path, so it names no place of its own.
fn library_in(folder: &Path) -> Option<PathBuf> {
    folder.is_absolute().then(|| folder.join("Common64").join("TcAdsDll.dll"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_full_path_names_the_library() {
        assert_eq!(library_in(Path::new(r"C:\TwinCAT\")), Some(PathBuf::from(r"C:\TwinCAT\Common64\TcAdsDll.dll")));
        for folder in ["", ".", "TwinCAT", r"..\TwinCAT", r"\TwinCAT", r"C:TwinCAT"] {
            assert_eq!(library_in(Path::new(folder)), None, "{folder}");
        }
    }
}
