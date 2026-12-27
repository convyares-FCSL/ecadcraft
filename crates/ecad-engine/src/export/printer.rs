//! The printers of this computer, and handing them a PDF through the system's own programs.
//!
//! # Semantics
//! - **Linux and macOS**: `lpstat` names the printers and `lp` takes the PDF. Each argument is given by itself, never
//!   through a shell. `lp` has its own copy of the file when it ends, so the file is removed then.
//! - **Windows**: the program that computer prints PDFs with is asked to print it (the shell's Print verb). It cannot be
//!   told a printer, so none are listed, and it may still read the file when it answers, so the file stays.
//! - **No way to print**: the PDF is left in a folder for the window to open.
//! - The PDFs lie in a folder of their own in the system's temporary folder, which only this person can read. One that had
//!   to stay is removed by a later print, a day on.
//! - What a program says when it refuses is given as it says it.
//!
//! Excluded: what is printed ([`super::print`]).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ecad_store::temporary::TemporaryFolder;

use super::printbook::Paper;
use crate::ProjectError;

/// How long the list of printers is waited for.
const LIST_WAIT: Duration = Duration::from_secs(10);
/// How often a running program is looked at.
const LOOK: Duration = Duration::from_millis(15);
/// What the folders of the PDFs start with, and how long one that had to stay is kept.
const FOLDER: &str = "ecadcraft-print-";
const KEPT: Duration = Duration::from_secs(24 * 60 * 60);
/// The variable the PDF's path is given to PowerShell in: a path is never part of a script.
const FILE_VARIABLE: &str = "ECAD_PRINT_FILE";

/// The printers of this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Printers {
    /// Their names, the system's default first.
    pub names: Vec<String>,
    /// Why there are none, as the system says it.
    pub said: Option<String>,
}

/// Where a print goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// To this printer.
    Printer(String),
    /// To the program this computer prints PDFs with.
    PdfProgram,
    /// Nowhere: the PDF is made, to be opened and printed from there.
    File,
}

/// Where a print went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    Printer(String),
    PdfProgram,
    /// The PDF, which nothing here could print.
    File(PathBuf),
}

/// How a printer is to print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sending {
    /// The print's name in the printer's queue.
    pub title: String,
    pub copies: u16,
    pub both_sides: bool,
    pub grey: bool,
}

/// A PDF to send: one paper, one way up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Part {
    pub pdf: Vec<u8>,
    pub sheets: usize,
    pub paper: &'static str,
    pub landscape: bool,
}

impl Printers {
    /// Those the system has. It may ask the network: never on the window's thread.
    #[must_use]
    pub fn find() -> Printers {
        if cfg!(windows) {
            return Printers::default();
        }
        let until = Instant::now() + LIST_WAIT;
        let ask = |arg: &str| {
            let mut c = Command::new("lpstat");
            // Its words are read, so they are asked for in English.
            c.arg(arg).env("LC_ALL", "C");
            finish(c, &|| Instant::now() > until)
        };
        let list = match ask("-e") {
            Ok(l) => l,
            Err(Unfinished::Missing) => return Printers::default(),
            Err(e) => return Printers { said: Some(e.words("lpstat")), ..Printers::default() },
        };
        let mut names: Vec<String> = list.out.lines().map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect();
        if names.is_empty() {
            return Printers { names, said: Some(list.err.trim().to_string()).filter(|s| !s.is_empty()) };
        }
        // `system default destination: Office-A3`.
        let default = ask("-d").ok().and_then(|d| Some(d.out.trim().rsplit_once(": ")?.1.to_string()));
        names.sort_by_key(|n| Some(n) != default.as_ref());
        Printers { names, said: None }
    }

    /// Where a print goes when `chosen` is asked for; the default printer when none is.
    #[must_use]
    pub fn way(&self, chosen: Option<&str>) -> Way {
        match chosen.or(self.names.first().map(String::as_str)) {
            _ if cfg!(windows) => Way::PdfProgram,
            Some(p) => Way::Printer(p.to_string()),
            None => Way::File,
        }
    }
}

/// The size `paper` has in a print job: its name in the standard every print system reads (PWG 5101.1).
fn media(paper: &str) -> &'static str {
    match Paper::ALL.into_iter().find(|p| p.name() == paper) {
        Some(Paper::A4) | None => "iso_a4_210x297mm",
        Some(Paper::A3) => "iso_a3_297x420mm",
        Some(Paper::A2) => "iso_a2_420x594mm",
        Some(Paper::A1) => "iso_a1_594x841mm",
        Some(Paper::A0) => "iso_a0_841x1189mm",
        Some(Paper::Letter) => "na_letter_8.5x11in",
        Some(Paper::Legal) => "na_legal_8.5x14in",
        Some(Paper::Tabloid) => "na_ledger_11x17in",
        Some(Paper::AnsiC) => "na_c_17x22in",
        Some(Paper::AnsiD) => "na_d_22x34in",
        Some(Paper::AnsiE) => "na_e_34x44in",
    }
}

/// `lp` for `file`, which holds `part`.
fn lp(printer: &str, file: &Path, part: &Part, copies: u16, s: &Sending) -> Command {
    // A landscape sheet is turned over its short edge, so the back is the same way up.
    let sides = match (s.both_sides, part.landscape) {
        (false, _) => "one-sided",
        (true, false) => "two-sided-long-edge",
        (true, true) => "two-sided-short-edge",
    };
    let mut c = Command::new("lp");
    c.args(["-d", printer, "-t", &s.title, "-n", &copies.to_string()]);
    // The size is in the PDF: the printer is not to fit it again.
    for o in [&format!("media={}", media(part.paper)), "print-scaling=none", &format!("sides={sides}"), "collate=true"] {
        c.args(["-o", o]);
    }
    if s.grey {
        c.args(["-o", "print-color-mode=monochrome"]);
    }
    c.arg(file);
    c
}

/// The program Windows prints PDFs with, for `file`.
fn windows_print(file: &Path) -> Command {
    let own = |root: std::ffi::OsString| PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut c = Command::new(std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from("powershell.exe"), own));
    let script = format!("$ErrorActionPreference='Stop'; Start-Process -FilePath $env:{FILE_VARIABLE} -Verb Print -WindowStyle Hidden");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &script]).env(FILE_VARIABLE, file);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// No console window shows (`CREATE_NO_WINDOW`).
        const NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(NO_WINDOW);
    }
    c
}

/// Send `parts` the way `way` says; `stop` ends it between two parts, or the program it waits for.
///
/// # Errors
/// The folder or a file could not be written, the printer's system refused (in its own words), or it was stopped; how
/// much had gone by then is said.
pub(crate) fn send(way: &Way, parts: &[Part], s: &Sending, stop: &AtomicBool) -> Result<Sent, ProjectError> {
    let mut folder = TemporaryFolder::new(FOLDER, KEPT).map_err(|e| ProjectError::refused(e.to_string()))?;
    let mut files = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        let name = super::printbook::volume_path(&format!("{}.pdf", file_name(&s.title)), i);
        let written = folder.write(&name, &p.pdf);
        files.push(written.map_err(|e| ProjectError::refused(format!("{name}: {e}")))?);
    }
    let whole = files.first().cloned().unwrap_or_default();
    let stopped = || stop.load(Ordering::Relaxed);
    match way {
        Way::File => {
            folder.keep();
            Ok(Sent::File(whole))
        }
        Way::PdfProgram => {
            // The program may read the file after it has answered.
            folder.keep();
            for _ in 0..s.copies {
                match finish(windows_print(&whole), &stopped) {
                    Ok(done) if done.status.success() => {}
                    Err(Unfinished::Stopped) => return Err(ProjectError::refused("Printing stopped. What was sent may still print.")),
                    // No program prints PDFs there.
                    _ => return Ok(Sent::File(whole)),
                }
            }
            Ok(Sent::PdfProgram)
        }
        Way::Printer(printer) => {
            let all: usize = parts.iter().map(|p| p.sheets).sum::<usize>() * usize::from(s.copies);
            let mut gone = 0;
            // One paper: the printer makes the copies. Several: the book is sent once for each copy, so each comes out whole.
            let (rounds, copies) = if parts.len() == 1 { (1, s.copies) } else { (s.copies, 1) };
            for _ in 0..rounds {
                for (part, file) in parts.iter().zip(&files) {
                    let after = if gone > 0 { format!(" {gone} of {all} sheets had gone to {printer}.") } else { String::new() };
                    if stopped() {
                        return Err(ProjectError::refused(if gone > 0 { format!("Printing stopped.{after}") } else { NOTHING_SENT.into() }));
                    }
                    let why = match finish(lp(printer, file, part, copies, s), &stopped) {
                        Ok(done) if done.status.success() => {
                            gone += part.sheets * usize::from(copies);
                            continue;
                        }
                        Ok(done) if done.err.trim().is_empty() => format!("lp: {}", done.status),
                        Ok(done) => done.err.trim().to_string(),
                        Err(Unfinished::Stopped) => {
                            return Err(ProjectError::refused(format!(
                                "Printing stopped while {printer} was being sent sheets: look in its queue.{after}"
                            )));
                        }
                        Err(e) => e.words("lp"),
                    };
                    return Err(ProjectError::refused(format!("{why}{after}")));
                }
            }
            Ok(Sent::Printer(printer.clone()))
        }
    }
}

/// Said when a print is stopped before anything was sent.
pub(crate) const NOTHING_SENT: &str = "Printing stopped. Nothing was sent.";

/// `title` as a file name every system takes.
fn file_name(title: &str) -> String {
    let name: String = title.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') { c } else { '_' }).collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() { "print".into() } else { name.into() }
}

/// What a program that ran to its end said.
struct Done {
    status: ExitStatus,
    out: String,
    err: String,
}

/// Why a program did not run to its end.
enum Unfinished {
    /// It is not on this computer.
    Missing,
    /// It was stopped, or took too long.
    Stopped,
    Failed(std::io::Error),
}

impl Unfinished {
    fn words(&self, program: &str) -> String {
        match self {
            Unfinished::Missing => format!("This computer has no {program}."),
            Unfinished::Stopped => format!("{program} did not answer."),
            Unfinished::Failed(e) => format!("{program}: {e}"),
        }
    }
}

/// Run `c` to its end, or until `stop`.
fn finish(mut c: Command, stop: &dyn Fn() -> bool) -> Result<Done, Unfinished> {
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Unfinished::Missing,
        _ => Unfinished::Failed(e),
    })?;
    // Read beside the wait: a program that says much would stand still on a full pipe.
    let (out, err) = (child.stdout.take().map(read_all), child.stderr.take().map(read_all));
    let status = loop {
        match child.try_wait().map_err(Unfinished::Failed)? {
            Some(s) => break s,
            None if stop() => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Unfinished::Stopped);
            }
            None => std::thread::sleep(LOOK),
        }
    };
    let text = |t: Option<std::thread::JoinHandle<Vec<u8>>>| String::from_utf8_lossy(&t.and_then(|t| t.join().ok()).unwrap_or_default()).into_owned();
    Ok(Done { status, out: text(out), err: text(err) })
}

fn read_all(mut from: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut all = Vec::new();
        let _ = from.by_ref().read_to_end(&mut all);
        all
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_a_file_name_on_every_system() {
        assert_eq!(file_name("Panel [A]: 24V/0V"), "Panel _A__ 24V_0V");
        assert_eq!(file_name(".."), "print");
    }

    #[test]
    fn windows_is_given_the_path_beside_the_script_never_in_it() {
        let c = windows_print(Path::new("a'; b.pdf"));
        assert!(c.get_args().all(|a| !a.to_string_lossy().contains("b.pdf")));
        assert!(c.get_envs().any(|(k, v)| k == FILE_VARIABLE && v.is_some_and(|v| v == "a'; b.pdf")));
    }
}
