//! Checks the libraries of the program, `library/iso` and `library/base`, with what each default value may be. The build of `ecad-iso`, which
//! makes their library files, stands below the crates that know it. Anything found stops the build, a note too, and is printed with its file
//! and line.

use std::path::{Path, PathBuf};

use ecad_library::disk::Disk;
use ecad_library::{With, check, source};

const NAMES: [&str; 2] = ["iso", "base"];

fn main() {
    let (mut read, mut wrong) = (Vec::new(), Vec::new());
    for name in NAMES {
        let folder: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "library", name].iter().collect();
        println!("cargo::rerun-if-changed={}", Path::new("../../library").join(name).display());
        match Disk::open(&folder) {
            Ok(disk) => read.push(source::read(&disk)),
            Err(e) => wrong.push(format!("library/{name} can't be opened: {e}")),
        }
    }
    if wrong.is_empty() {
        check(&mut read, &With { registry: Some(&ecad_drawing_style::REGISTRY), ..With::default() });
        for (name, library) in NAMES.iter().zip(&read) {
            wrong.extend(library.findings.kept().iter().map(|f| format!("library/{name}/{f}")));
        }
    }
    for line in wrong {
        println!("cargo::error={line}");
    }
}
