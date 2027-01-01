//! Makes the library file of `library/iso` in `OUT_DIR`, with the reader, the checker and the Build that `--build-library` uses. Anything
//! found in the folder stops the build, a note too, and is printed with its file and line.

use std::path::{Path, PathBuf};

use ecad_library::disk::Disk;
use ecad_library::file::{ENDING, build};
use ecad_library::{ISO, With, check, source};

fn main() {
    if let Err(lines) = make() {
        for line in lines {
            println!("cargo::error={line}");
        }
    }
}

fn make() -> Result<(), Vec<String>> {
    let folder: PathBuf = ["..", "..", "library", "iso"].iter().collect();
    println!("cargo::rerun-if-changed={}", folder.display());
    let one = |e: String| vec![e];
    let disk = Disk::open(&folder).map_err(|e| one(format!("library/iso can't be opened: {e}")))?;
    let mut read = [source::read(&disk)];
    check(&mut read, &With::default());
    let [library] = read;
    let found: Vec<String> = library.findings.kept().iter().map(|f| format!("library/iso/{f}")).collect();
    if !found.is_empty() {
        return Err(found);
    }
    if library.contents.header.as_ref().is_none_or(|h| h.id != ISO) {
        return Err(one("library/iso/library.toml: its ID is not the one that projects find its symbols by".into()));
    }
    let out = std::env::var_os("OUT_DIR").ok_or_else(|| one("OUT_DIR is not set".into()))?;
    let path = Path::new(&out).join("iso").with_extension(ENDING);
    let writer = format!("ecad {}", env!("CARGO_PKG_VERSION"));
    build(&disk, &library, &path, &writer).map_err(|e| one(format!("the library file of library/iso was not made: {e}")))
}
