//! Libraries from the command line: checked (`--check-library`), made a file of (`--build-library`) and written out as text
//! (`--write-library`). What is wrong is printed.
//!
//! The reader, the rules and the file are `ecad-library`'s. Here are the words of the answer. The libraries in the program, ISO and its base,
//! are open beside those that are checked.

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use ecad_library::With;
use ecad_library::disk::Disk;
use ecad_library::file::LibraryFile;
use ecad_library::findings::Weight;
use ecad_library::source::{Opened, read};

/// The library at `path`, a source folder or a file.
fn opened(path: &str) -> Result<Opened, String> {
    if Path::new(path).is_file() {
        return Ok(LibraryFile::open(Path::new(path)).map_err(|e| format!("the library {path} can't be opened: {e}"))?.read());
    }
    Ok(read(&folder(path)?))
}

fn folder(path: &str) -> Result<Disk, String> {
    Disk::open(Path::new(path)).map_err(|e| format!("the folder {path} can't be opened: {e}"))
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
    let built_in = ecad_iso::libraries().map_err(|e| format!("the libraries in the program can't be read: {e}"))?;
    ecad_library::check(libraries, &With { registry: Some(&ecad_drawing_style::REGISTRY), built_in, missing });
    for (name, library) in named.iter().zip(&*libraries) {
        report(out, Path::new(name), library).map_err(not_said)?;
    }
    let faults = [Weight::Refused, Weight::NoStandard, Weight::LeftOut];
    Ok(libraries.iter().all(|l| faults.iter().all(|w| l.findings.count(*w) == 0)))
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
        if library.findings.refused() || !library.lacks.is_empty() {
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
    let heads = [
        (Weight::Refused, "The library is refused"),
        (Weight::NoStandard, "It can't be a standard"),
        (Weight::LeftOut, "Left out"),
        (Weight::Note, "Notes"),
    ];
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
