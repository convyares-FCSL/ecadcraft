//! `ecad-mcp --check-library`: the source folders of libraries checked, and what is wrong printed.
//!
//! The reader and the rules are `ecad-library`'s. Here are the folder on the disk and the words of the answer.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ecad_library::findings::Weight;
use ecad_library::source::{Entry, Folder, Opened, What, read};
use ecad_library::{With, check};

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

/// Checks `folders`, each with the others, and prints what is found.
pub fn run(folders: &[String], missing: bool) -> ExitCode {
    let mut libraries = Vec::with_capacity(folders.len());
    for folder in folders {
        match Disk::open(folder) {
            Ok(disk) => libraries.push(read(&disk)),
            Err(e) => {
                eprintln!("ecad-mcp: the folder {folder} can't be opened: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    check(&mut libraries, &With { registry: Some(&ecad_drawing_style::REGISTRY), missing });
    let mut out = io::stdout().lock();
    for (folder, library) in folders.iter().zip(&libraries) {
        if let Err(e) = report(&mut out, Path::new(folder), library) {
            eprintln!("ecad-mcp: the answer can't be written: {e}");
            return ExitCode::FAILURE;
        }
    }
    let wrong = |l: &Opened| l.findings.count(Weight::Refused) + l.findings.count(Weight::LeftOut) > 0;
    if libraries.iter().any(wrong) { ExitCode::from(3) } else { ExitCode::SUCCESS }
}

fn report(out: &mut impl Write, folder: &Path, l: &Opened) -> io::Result<()> {
    let (c, t) = (&l.contents, &l.tally);
    match &c.header {
        Some(h) => writeln!(out, "{} {} ({})", h.name, h.version, folder.display())?,
        None => writeln!(out, "{}", folder.display())?,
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
        ];
        let there: Vec<String> = counts.iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{what} {n}")).collect();
        let there = if there.is_empty() { "nothing yet".into() } else { there.join(", ") };
        writeln!(out, "  It has: {there}. Read: files {}, kB {}", t.files, t.bytes.div_ceil(1024))?;
    }
    Ok(())
}
