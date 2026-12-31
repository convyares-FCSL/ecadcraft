//! Libraries from the command line: checked (`--check-library`), made a file of (`--build-library`) and written out as text
//! (`--write-library`). What is wrong is printed.
//!
//! The reader, the rules and the file are `ecad-library`'s. Here are the folder on the disk and the words of the answer.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ecad_library::With;
use ecad_library::file::LibraryFile;
use ecad_library::findings::Weight;
use ecad_library::source::{Entry, Folder, Opened, What, read};

/// A folder on the disk. Nothing outside it is listed or read, whatever its files are called or lead to.
struct Disk {
    /// Without links in it.
    root: PathBuf,
}

impl Disk {
    fn open(folder: &str) -> io::Result<Disk> {
        let root = std::fs::canonicalize(folder)?;
        if root.is_dir() { Ok(Disk { root }) } else { Err(io::ErrorKind::NotADirectory.into()) }
    }

    /// Where `path` is, when that is in the folder.
    fn inside(&self, path: &str) -> io::Result<PathBuf> {
        let whole = path.split('/').filter(|n| !n.is_empty()).fold(self.root.clone(), |p, n| p.join(n));
        let whole = std::fs::canonicalize(whole)?;
        if whole.starts_with(&self.root) { Ok(whole) } else { Err(io::Error::new(io::ErrorKind::PermissionDenied, "it is outside the folder")) }
    }
}

impl Folder for Disk {
    fn list(&self, folder: &str) -> io::Result<Vec<Entry>> {
        let one = |e: io::Result<std::fs::DirEntry>| {
            let e = e?;
            let ty = e.file_type()?;
            let is = if ty.is_symlink() {
                What::Link
            } else if ty.is_dir() {
                What::Folder
            } else if ty.is_file() {
                What::File(e.metadata()?.len())
            } else {
                What::Other
            };
            Ok(Entry { name: e.file_name().to_string_lossy().into_owned(), is })
        };
        std::fs::read_dir(self.inside(folder)?)?.map(one).collect()
    }

    fn read(&self, file: &str, most: u64) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        std::fs::File::open(self.inside(file)?)?.take(most).read_to_end(&mut out)?;
        Ok(out)
    }
}

/// The library at `path`, a source folder or a file.
fn opened(path: &str) -> Result<Opened, String> {
    if Path::new(path).is_file() {
        return Ok(LibraryFile::open(Path::new(path)).map_err(|e| format!("the library {path} can't be opened: {e}"))?.read());
    }
    Ok(read(&folder(path)?))
}

fn folder(path: &str) -> Result<Disk, String> {
    Disk::open(path).map_err(|e| format!("the folder {path} can't be opened: {e}"))
}

/// Runs `f` and gives its exit code; what it could not do is printed.
fn answer(f: impl FnOnce(&mut io::StdoutLock<'_>) -> Result<bool, String>) -> ExitCode {
    match f(&mut io::stdout().lock()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(3),
        Err(e) => {
            eprintln!("ecad-mcp: {e}");
            ExitCode::FAILURE
        }
    }
}

fn not_said(e: io::Error) -> String {
    format!("the answer can't be written: {e}")
}

/// Checks `libraries` and prints what is found in each; whether all of each can be used.
fn checked(out: &mut impl Write, named: &[String], libraries: &mut [Opened], missing: bool) -> Result<bool, String> {
    ecad_library::check(libraries, &With { registry: Some(&ecad_drawing_style::REGISTRY), missing });
    for (name, library) in named.iter().zip(&*libraries) {
        report(out, Path::new(name), library).map_err(not_said)?;
    }
    Ok(libraries.iter().all(|l| l.findings.count(Weight::Refused) + l.findings.count(Weight::LeftOut) == 0))
}

/// Checks `libraries`, each with the others.
pub fn check(libraries: &[String], missing: bool) -> ExitCode {
    answer(|out| {
        let mut read = libraries.iter().map(|l| opened(l)).collect::<Result<Vec<_>, _>>()?;
        checked(out, libraries, &mut read, missing)
    })
}

/// Checks the source folder `from` and makes the library file `to` of it. What the check left out is not in the file.
pub fn build(from: &str, to: &str) -> ExitCode {
    answer(|out| {
        let disk = folder(from)?;
        let mut library = [read(&disk)];
        let whole = checked(out, &[from.to_string()], &mut library, false)?;
        let [library] = library;
        if library.findings.refused() {
            return Ok(false);
        }
        ecad_library::file::build(&disk, &library, Path::new(to), &ecad_engine::project::writer()).map_err(|e| format!("{to} was not made: {e}"))?;
        writeln!(out, "  Made: {to}").map_err(not_said)?;
        Ok(whole)
    })
}

/// Writes the library file `from` out as the text of a source folder to `to`, which is new or empty.
pub fn write_out(from: &str, to: &str) -> ExitCode {
    answer(|out| {
        let library = LibraryFile::open(Path::new(from)).map_err(|e| format!("the library {from} can't be opened: {e}"))?;
        let findings = library.write_out(Path::new(to)).map_err(|e| format!("{from} was not written out: {e}"))?;
        for f in findings.kept() {
            writeln!(out, "Left out: {f}").map_err(not_said)?;
        }
        let h = library.header();
        writeln!(out, "{} {} is text in {to}. A library file has no comments, so there are none in it.", h.name, h.version).map_err(not_said)?;
        Ok(findings.count(Weight::LeftOut) == 0)
    })
}

fn report(out: &mut impl Write, path: &Path, l: &Opened) -> io::Result<()> {
    let (c, t) = (&l.contents, &l.tally);
    match &c.header {
        Some(h) => writeln!(out, "{} {} ({})", h.name, h.version, path.display())?,
        None => writeln!(out, "{}", path.display())?,
    }
    let heads = [(Weight::Refused, "The library is refused"), (Weight::LeftOut, "Left out"), (Weight::Note, "Notes")];
    for (weight, head) in heads {
        let all = l.findings.count(weight);
        if all == 0 {
            continue;
        }
        writeln!(out, "  {head}: {all}")?;
        let kept: Vec<_> = l.findings.kept().iter().filter(|f| f.weight == weight).collect();
        for f in &kept {
            writeln!(out, "    {f}")?;
        }
        if kept.len() < all {
            writeln!(out, "    and {} more", all - kept.len())?;
        }
    }
    if !l.findings.refused() {
        let counts = [
            (c.symbols.len(), "symbols"),
            (c.terminal_types.len(), "terminal types"),
            (c.parts.len(), "parts"),
            (c.part_terminals.len(), "terminals of parts"),
            (c.defaults.len(), "default values"),
            (c.pictures.len(), "pictures and data sheets"),
        ];
        let there: Vec<String> = counts.iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{what} {n}")).collect();
        let there = if there.is_empty() { "nothing yet".into() } else { there.join(", ") };
        writeln!(out, "  It has: {there}. Read: files {}, kB {}", t.files, t.bytes.div_ceil(1024))?;
    }
    Ok(())
}
