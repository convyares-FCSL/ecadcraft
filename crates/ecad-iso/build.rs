//! Makes the library files of `library/iso` and `library/base` in `OUT_DIR`, with the reader, the checker and the Build that
//! `--build-library` uses. Anything found in a folder stops the build, a note too, and is printed with its file and line.
//!
//! What a default value may be is known above this crate, so a test of `ecad-drawing-style` checks the values.

use std::path::{Path, PathBuf};

use ecad_library::disk::Disk;
use ecad_library::file::{ENDING, build};
use ecad_library::source::Opened;
use ecad_library::{ISO, NO_REGISTRY, With, check, source};

const NAMES: [&str; 2] = ["iso", "base"];

fn main() {
    if let Err(lines) = make() {
        for line in lines {
            println!("cargo::error={line}");
        }
    }
}

fn open(name: &str) -> Result<(Disk, Opened), Vec<String>> {
    let folder: PathBuf = ["..", "..", "library", name].iter().collect();
    println!("cargo::rerun-if-changed={}", folder.display());
    let disk = Disk::open(&folder).map_err(|e| vec![format!("library/{name} can't be opened: {e}")])?;
    let read = source::read(&disk);
    Ok((disk, read))
}

fn make() -> Result<(), Vec<String>> {
    let one = |e: String| vec![e];
    let (mut disks, mut read) = (Vec::new(), Vec::new());
    for name in NAMES {
        let (disk, library) = open(name)?;
        disks.push(disk);
        read.push(library);
    }
    check(&mut read, &With::default());
    let of = |(name, l): (&str, &Opened)| -> Vec<String> {
        l.findings.kept().iter().filter(|f| f.what != NO_REGISTRY).map(|f| format!("library/{name}/{f}")).collect()
    };
    let found: Vec<String> = NAMES.into_iter().zip(&read).flat_map(of).collect();
    if !found.is_empty() {
        return Err(found);
    }
    let header = |i: usize| read.get(i).and_then(|l| l.contents.header.as_ref());
    if header(0).is_none_or(|h| h.id != ISO) {
        return Err(one("library/iso/library.toml: its ID is not the one that projects find its symbols by".into()));
    }
    if header(0).and_then(|h| h.stands_on) != header(1).map(|h| h.id) {
        return Err(one("library/iso/library.toml: it does not stand on library/base".into()));
    }
    let out = std::env::var_os("OUT_DIR").ok_or_else(|| one("OUT_DIR is not set".into()))?;
    let writer = format!("ecad {}", env!("CARGO_PKG_VERSION"));
    for ((name, disk), library) in NAMES.into_iter().zip(&disks).zip(&read) {
        let path = Path::new(&out).join(name).with_extension(ENDING);
        build(disk, library, &path, &writer).map_err(|e| one(format!("the library file of library/{name} was not made: {e}")))?;
    }
    Ok(())
}
