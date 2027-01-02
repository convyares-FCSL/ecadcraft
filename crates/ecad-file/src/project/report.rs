//! What opening and saving report: their errors, a save's result and the damage found.

use crate::FileError;
use crate::record::{FIRST_VERSION, SCHEMA_VERSION};
use crate::store::StoreError;

/// A file of another record version than this build's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherVersion {
    /// Its `schema_version`.
    pub file: u64,
    /// The version of the program that last wrote it (`0.6.0`), when the file says so.
    pub program: Option<String>,
}

/// How a file of another record version stands to this build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    /// From before [`FIRST_VERSION`]: no release opens it but the one that wrote it.
    BeforeFirst,
    /// From [`FIRST_VERSION`] on, and older than this build's.
    Older,
    /// It can hold things this build does not know, or that mean something else by now, so nothing of it is shown.
    Newer,
}

/// What the program writes in `meta.writer` before its version.
const WRITER: &str = "ecad ";

impl OtherVersion {
    /// The file of version `file` that `writer` (its `meta.writer`) last wrote. What does not look like a version of the program is
    /// not repeated to a person.
    pub fn new(file: u64, writer: Option<&str>) -> Self {
        let program = writer.and_then(|w| w.strip_prefix(WRITER)).filter(|v| {
            let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+');
            v.starts_with(|c: char| c.is_ascii_digit()) && v.len() <= 40 && v.chars().all(plain)
        });
        Self { file, program: program.map(str::to_string) }
    }

    /// The program that last wrote it, with its version when that is known.
    pub fn saved_by(&self) -> String {
        self.program.as_ref().map_or_else(|| "ECADCraft".into(), |v| format!("ECADCraft {v}"))
    }

    pub fn age(&self) -> Age {
        match self.file {
            v if v < FIRST_VERSION => Age::BeforeFirst,
            v if v < SCHEMA_VERSION => Age::Older,
            _ => Age::Newer,
        }
    }
}

impl std::fmt::Display for OtherVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let file = self.file;
        let by = self.saved_by();
        match self.age() {
            Age::BeforeFirst => write!(
                f,
                "it was last saved by {by}, from before the first public release (file version {file}), and no later one opens it. It was left as it is: \
                 open it with the ECADCraft that saved it"
            ),
            Age::Older => write!(f, "it was last saved by {by}, which is older than this one (file version {file})"),
            Age::Newer => write!(
                f,
                "it was last saved by {by}, which is newer than this one (file version {file}), and can hold things this one does not know. It was left as it \
                 is: open it with that version or a later one"
            ),
        }
    }
}

impl std::error::Error for OtherVersion {}

/// Why a file could not be opened at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    #[error("{0}")]
    Store(#[from] StoreError),
    #[error("{0}")]
    Unsupported(String),
    /// The file is of another record version. It is left as it is.
    #[error("{0}")]
    OtherVersion(#[from] OtherVersion),
    /// An older file that could not be brought up to date whole. It is left as it is.
    #[error(
        "it was last saved by {}, which is older than this one, and could not be brought up to date: {why}. It was left as it is: open it \
         with the ECADCraft that saved it, and make a new file of it there with Save As",
        from.saved_by()
    )]
    NotUpdated { from: OtherVersion, why: String },
    /// The container facts or the branch are unusable.
    #[error("the file is damaged: {0}")]
    Damaged(FileError),
    /// The file is damaged and no state of any branch in it can be proved. Holds what was found wrong first.
    #[error(
        "it is damaged and nothing of the project in it can be read, so it was left as it is. Open a copy of it instead: from a backup, or \
         from OneDrive's version history if its folder is in OneDrive"
    )]
    NothingSound(String),
}

/// Why a save did not complete. The file then holds exactly what it held before, and the
/// project is still unsaved.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SaveError {
    #[error("the file was opened read-only: {0}")]
    ReadOnly(String),
    #[error("the file was changed by something else ({0}); it was not modified; use Save As")]
    ExternalChange(String),
    #[error("{0}")]
    Store(#[from] StoreError),
    #[error("could not encode: {0}")]
    Encode(FileError),
}

/// Why a branch action (create, rename, archive, reopen, switch) did not happen. The file is then
/// unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BranchError {
    #[error("the file was opened read-only: {0}")]
    ReadOnly(String),
    /// Refused, in words for the user.
    #[error("{0}")]
    Refused(String),
    /// Reopening a branch whose name another open branch now has: rename it first.
    #[error("Another open branch is called \"{0}\"; give this one a new name.")]
    NameTaken(String),
    #[error("{0}")]
    Store(#[from] StoreError),
}

/// What a successful save wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    pub first_seq: u64,
    pub last_seq: u64,
    /// Bytes of new rows and chunks (before redb's own overhead).
    pub bytes: u64,
    pub chunks_written: usize,
    /// Snapshots written (versions and automatic).
    pub snapshots: usize,
}

/// What a check found wrong while opening: the project opens read-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damage {
    /// The transaction (or snapshot point) that failed, when known.
    pub seq: Option<u64>,
    pub detail: String,
}

/// What opening found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The branch's recorded head.
    pub head: u64,
    /// The last transaction that verified (equal to `head` unless damaged).
    pub verified_seq: u64,
    /// The snapshot the project was opened from (0: the project root).
    pub snapshot_seq: u64,
    /// Transactions replayed after the snapshot.
    pub tail: u64,
    /// redb repaired the file while opening it (it was not closed cleanly).
    pub repaired: bool,
    pub damage: Option<Damage>,
    /// The numbers of the pages with an underlay whose kept drawing the file has lost.
    pub lost_underlays: Vec<String>,
    /// The names of the pictures whose bytes a damaged file has lost.
    pub lost_pictures: Vec<String>,
    /// How many part views of panels from 3D a damaged file has lost.
    pub lost_views: usize,
    /// Which state is shown, when the file did not open whole ([`super::Project::open_sound`]).
    pub shown: Option<Shown>,
}

/// The state shown of a damaged file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// When its last change was made (milliseconds since 1970), if that can be read.
    pub time_ms: Option<u64>,
    /// How many changes came after it; `None` when the file no longer says.
    pub missing: Option<u64>,
    /// The branch shown.
    pub branch: String,
    /// The branch that should be shown and cannot be.
    pub instead_of: Option<LostBranch>,
}

/// A branch of which nothing can be proved: its name, if that still reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostBranch {
    pub name: Option<String>,
}

impl Report {
    /// The one sentence a person reads when a damaged file was opened: which state it is and what is missing. `time`
    /// writes a time (milliseconds since 1970) for them. `None` when the file opened whole.
    pub fn damaged_sentence(&self, time: impl Fn(u64) -> String) -> Option<String> {
        let shown = self.shown.as_ref()?;
        let mut s = String::from("Opened read-only: the file is damaged and is kept as it is; ");
        match &shown.instead_of {
            Some(LostBranch { name: Some(name) }) => s.push_str(&format!("branch \"{name}\" cannot be read, so this is branch \"{}\"", shown.branch)),
            Some(LostBranch { name: None }) => {
                s.push_str(&format!("the branch shown last cannot be read, so this is branch \"{}\"", shown.branch));
            }
            None => s.push_str("this is the project"),
        }
        let changes = |n: u64| if n == 1 { "change".to_string() } else { format!("{n} changes") };
        match (shown.missing, shown.time_ms.map(time)) {
            (Some(0), _) => s.push_str(" with every change that was saved"),
            (Some(n), Some(t)) => s.push_str(&format!(" as it was on {t}, without the {} after it", changes(n))),
            (Some(n), None) => s.push_str(&format!(" without its last {}", changes(n))),
            (None, Some(t)) => s.push_str(&format!(" as it was on {t}, and whether anything was changed after that is not known")),
            (None, None) => s.push_str(", and whether its last changes are here is not known"),
        }
        match self.lost_underlays.as_slice() {
            [] if self.lost_pictures.is_empty() && self.lost_views == 0 => s.push_str(". Save As makes a sound new file from it."),
            [] => {}
            [page] => s.push_str(&format!(
                ". The kept drawing of the underlay on page {page} is lost. Save As makes a sound new file from the rest, without that underlay."
            )),
            pages => s.push_str(&format!(
                ". The kept drawings of underlays on pages {} are lost. Save As makes a sound new file from the rest, without those underlays.",
                pages.join(", ")
            )),
        }
        let names: Vec<String> = self.lost_pictures.iter().map(|n| format!("\"{n}\"")).collect();
        match names.as_slice() {
            [] => {}
            [name] => s.push_str(&format!(". The picture {name} is lost: Save As makes a sound new file, and Replace puts the picture back there.")),
            names => s.push_str(&format!(
                ". The pictures {} are lost: Save As makes a sound new file, and Replace puts each picture back there.",
                names.join(", ")
            )),
        }
        match self.lost_views {
            0 => {}
            1 => s.push_str(". A part view of a panel from 3D is lost: Save As makes a sound new file without it."),
            n => s.push_str(&format!(". {n} part views of panels from 3D are lost: Save As makes a sound new file without them.")),
        }
        Some(s)
    }

    /// One paragraph for the user.
    pub fn describe(&self) -> String {
        let mut s = format!("Opened: {} transactions (from the snapshot at {}, then {} replayed).", self.verified_seq, self.snapshot_seq, self.tail);
        if self.repaired {
            s.push_str(" The file was not closed cleanly last time and was recovered to its last save.");
        }
        if let Some(d) = &self.damage {
            s.push_str(&format!(
                " Opened read-only: {}{}. {} of {} transactions verified; use Save As to keep them.",
                d.seq.map_or(String::new(), |q| format!("at transaction {q}, ")),
                d.detail,
                self.verified_seq,
                self.head
            ));
        }
        s
    }
}
