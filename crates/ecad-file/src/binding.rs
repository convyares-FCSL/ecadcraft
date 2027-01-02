//! A project's file on disk (container version 2): the
//! binding between a project (ecad-engine's `Project`) and its `.ecadproj` file, through
//! [`crate::disk::DiskProject`], and the checks on a path typed for one.
//!
//! It reads no environment: the home folder is passed in ([`normalize_with`]).

use crate::Report;
use ecad_model::{Ledger, ProjectId};

/// The ending of a project file's name, without its dot. Every place that names a project file, looks for one or
/// chooses one takes it from here.
pub const ENDING: &str = "ecadproj";

/// Why a path typed for a project file cannot be used ([`normalize_with`], [`expand_home`]).
///
/// # Semantics
/// The `Display` text says what is wrong and what to type instead; nothing was opened or written.
///
/// # Example
/// ```
/// use ecad_file::binding::{normalize_with, PathError};
/// assert_eq!(normalize_with("plan.dxf", None), Err(PathError::Extension { ext: "dxf".into(), path: "plan.dxf".into() }));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    /// Nothing was typed.
    #[error("Save As needs a file name (a .{ENDING} file)")]
    Empty,
    /// A folder, not a file.
    #[error("Save As needs a file name (a .{ENDING} file), not a folder ({0})")]
    Folder(String),
    /// `C:` or `C:name`: relative to that drive's current folder.
    #[error("{path} is relative to drive {drive}:'s current folder; type a full path such as {drive}:\\dev\\ecad-projects\\demo")]
    DriveRelative { path: String, drive: char },
    /// A leading `~` without a known home folder.
    #[error("{HOME_UNKNOWN}")]
    HomeUnknown,
    /// The expanded path is not valid Unicode.
    #[error("{0} is not a valid Unicode path")]
    NotUnicode(String),
    /// `.`, `..` or `.ecadproj`: no file name.
    #[error("Save As needs a file name (a .{ENDING} file), not {name} ({path})")]
    NoName { name: String, path: String },
    /// `:` in the file name.
    #[error("{0} cannot be used: a file name cannot contain ':'")]
    Colon(String),
    /// A trailing dot, which Windows drops.
    #[error("{0} cannot be used: Windows drops a file name's trailing dot; remove it")]
    TrailingDot(String),
    /// A double quote in the file name: half of a quoted path, which Windows can't store.
    #[error("{0} cannot be used: a file name can't hold a double quote; remove it")]
    Quote(String),
    /// A device name Windows reserves (`CON`, `NUL`, `COM1`, …).
    #[error("{name} cannot be used: {device} is a name Windows reserves for a device; choose another")]
    Reserved { name: String, device: String },
    /// An extension other than `.ecadproj`.
    #[error("ECAD projects are saved as .{ENDING} files, not .{ext} ({path})")]
    Extension { ext: String, path: String },
}

/// Why a project file could not be opened or saved through its [`Binding`].
///
/// # Semantics
/// Nothing more is acknowledged than before: a failed open binds nothing, a failed save keeps the
/// previous binding and the project unsaved.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BindingError {
    /// The file exists but is not an ECAD project file.
    #[error("could not open {0}: it is not an ECAD project file")]
    NotAProject(String),
    /// Save with no file yet.
    #[error("this project has no file yet; use Save As and choose a .{ENDING} file")]
    NoFileYet,
    /// Opening or saving on disk failed.
    #[error(transparent)]
    Disk(#[from] crate::disk::DiskError),
}

/// Where a project's file stands, for status displays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileStatus {
    /// The bound file.
    pub path: Option<String>,
    /// The bound file's name without its folder, as the window title shows it.
    pub display_name: Option<String>,
    /// Why the project cannot be saved to that file (damaged, or another session is editing it).
    pub read_only: Option<String>,
    /// It is read-only because another window has it open.
    pub open_elsewhere: bool,
    /// The last Save As replaced its target, but durability was not confirmed; Save confirms it.
    pub unconfirmed: bool,
}

/// The outcome of writing a project to a new file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// Durable and acknowledged.
    Confirmed,
    /// In place, but its durability could not be confirmed: the message says what failed.
    Unconfirmed(String),
}

/// What opening a project file found.
#[derive(Debug)]
pub struct Opened {
    pub binding: Binding,
    pub ledger: Ledger,
    pub report: Report,
    pub project: ProjectId,
    /// A lock file left by a session that ended without releasing it, reclaimed: its record.
    pub reclaimed_lock: Option<String>,
    /// It was a file of an older release.
    pub updated: Option<crate::disk::Updated>,
    /// The tag high-water mark at the snapshot the ledger starts from.
    pub tag_high: ecad_model::naming::tag::HighWater,
}

/// The file a project is bound to, holding its writer lock while bound.
#[derive(Debug, Default)]
pub struct Binding {
    disk: Option<Box<crate::disk::DiskProject>>,
}

/// What the debugger's Storage view shows of a version 2 file (copies; no file access).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StorageFacts {
    /// The branch this session edits.
    pub branch: String,
    /// The branch head in the file.
    pub head: u64,
    /// The snapshot the next one is built from (the latest written or opened from).
    pub snapshot_seq: u64,
    /// Transactions between automatic snapshots.
    pub snapshot_every: u64,
    /// What the last save wrote: first and last `seq`, bytes, chunks and snapshots written.
    pub last_save: Option<crate::Saved>,
    pub writable: bool,
}

impl StorageFacts {
    /// The facts of the project in a file (copies; no file access).
    pub fn of(p: &crate::Project) -> Self {
        StorageFacts {
            branch: format!("{} ({})", p.branch_record().name, p.branch().hex()),
            head: p.head().0,
            snapshot_seq: p.snapshot_seq(),
            snapshot_every: p.snapshot_every(),
            last_save: p.last_save().cloned(),
            writable: p.read_only().is_none(),
        }
    }
}

/// Refuse a file that exists but is not an ECAD project (a file that cannot be read is left to
/// opening, which says why).
fn not_a_project(path: &str) -> Result<(), BindingError> {
    if crate::disk::starts_like_project(std::path::Path::new(path)).ok() == Some(false) {
        return Err(BindingError::NotAProject(path.to_string()));
    }
    Ok(())
}

/// What a path starting with `~` says when the home folder is not known.
pub const HOME_UNKNOWN: &str = "the home folder is not known, so ~ cannot be used; type the full path";

/// Device names Windows reserves in every folder (`CON.ecadproj` is the console, not a file). Refused
/// on every platform, so that a project's file name works everywhere.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5",
    "LPT6", "LPT7", "LPT8", "LPT9",
];

/// `path` with a leading `~`, `~/` or `~\` replaced by `home`, the rest joined component by
/// component (split on `/` and `\`) with `Path::join`, so that it uses the platform's separator.
/// Any other path is returned as typed.
///
/// # Errors
/// The path starts with `~` but `home` is `None` (a folder literally named `~` is never made).
pub fn expand_home(path: &str, home: Option<&std::path::Path>) -> Result<std::path::PathBuf, PathError> {
    let rest = match path.strip_prefix('~') {
        Some("") => "",
        Some(r) if r.starts_with(['/', '\\']) => r.trim_start_matches(['/', '\\']),
        _ => return Ok(std::path::PathBuf::from(path)),
    };
    let home = home.ok_or(PathError::HomeUnknown)?;
    Ok(rest.split(['/', '\\']).filter(|c| !c.is_empty()).fold(home.to_path_buf(), |p, c| p.join(c)))
}

/// A `.ecadproj` path from what the user typed, with the home folder given: surrounding spaces
/// trimmed, a leading `~` expanded to `home`, and `.ecadproj` added when there is no extension.
///
/// # Errors
/// Empty, no file name (a folder, `.`, `..`, `.ecadproj`), a drive-relative path (`C:`, `C:name`),
/// `:` or `"` in the file name, a trailing dot, `~` without a known home, a reserved device name
/// (`CON.ecadproj`), or a different extension. A path it returns normalises to itself.
pub fn normalize_with(path: &str, home: Option<&std::path::Path>) -> Result<String, PathError> {
    let mut p = path.trim();
    // Explorer's "Copy as path" puts the path in double quotes.
    if let Some(inner) = p.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        p = inner.trim();
    }
    if p.is_empty() {
        return Err(PathError::Empty);
    }
    if p == "~" || p.ends_with(['/', '\\']) {
        return Err(PathError::Folder(p.to_string()));
    }
    let mut chars = p.chars();
    if let (Some(drive), Some(':')) = (chars.next(), chars.next())
        && drive.is_ascii_alphabetic()
        && !chars.next().is_some_and(|c| c == '/' || c == '\\')
    {
        return Err(PathError::DriveRelative { path: p.to_string(), drive });
    }
    let full = expand_home(p, home)?;
    let p = full.to_str().ok_or_else(|| PathError::NotUnicode(full.display().to_string()))?;
    // The last component after either separator, so that a Windows path reads the same everywhere.
    let name = p.rsplit(['/', '\\']).next().unwrap_or(p);
    if name == "." || name == ".." || name.strip_prefix('.').is_some_and(|n| n.eq_ignore_ascii_case(ENDING)) {
        return Err(PathError::NoName { name: name.to_string(), path: p.to_string() });
    }
    if name.contains(':') {
        return Err(PathError::Colon(name.to_string()));
    }
    if name.ends_with('.') {
        return Err(PathError::TrailingDot(name.to_string()));
    }
    if name.contains('"') {
        return Err(PathError::Quote(name.to_string()));
    }
    let device = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    if RESERVED.contains(&device.as_str()) {
        return Err(PathError::Reserved { name: name.to_string(), device });
    }
    let ext = std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
    match ext.as_deref() {
        None => Ok(format!("{p}.{ENDING}")),
        Some(ENDING) => Ok(p.to_string()),
        Some(other) => Err(PathError::Extension { ext: other.to_string(), path: p.to_string() }),
    }
}

/// What a project goes on with after a Save As ([`Binding::take_copy`]).
#[derive(Debug)]
pub struct Taken {
    pub written: Written,
    /// The new file has no earlier history: the ledger was replaced.
    pub history_lost: bool,
    /// The file before. Dropping it lets go of its lock, which can wait for a busy disk.
    pub before: Option<Box<crate::disk::DiskProject>>,
}

impl Binding {
    /// Open the project file at `path` (already normalised): take its writer lock and open it
    /// from its latest snapshot.
    ///
    /// # Errors
    /// The file cannot be read or is not a project file this build supports.
    pub fn open(path: &str, seed: u64, writer: &str) -> Result<Opened, BindingError> {
        not_a_project(path)?;
        let o = crate::disk::DiskProject::open(std::path::Path::new(path), seed, writer)?;
        let project = o.project.project().project_id();
        let tag_high = o.project.project().base_tag_high().clone();
        Ok(Opened {
            binding: Binding { disk: Some(Box::new(o.project)) },
            ledger: o.ledger,
            report: o.report,
            project,
            reclaimed_lock: o.reclaimed_lock,
            updated: o.updated,
            tag_high,
        })
    }

    /// [`Binding::open`] for reading only: no writer lock, and the file is never changed.
    ///
    /// # Errors
    /// As [`Binding::open`].
    pub fn open_read_only(path: &str, seed: u64, writer: &str) -> Result<Opened, BindingError> {
        not_a_project(path)?;
        let o = crate::disk::DiskProject::open_read_only(std::path::Path::new(path), seed, writer)?;
        let project = o.project.project().project_id();
        let tag_high = o.project.project().base_tag_high().clone();
        Ok(Opened {
            binding: Binding { disk: Some(Box::new(o.project)) },
            ledger: o.ledger,
            report: o.report,
            project,
            reclaimed_lock: o.reclaimed_lock,
            updated: o.updated,
            tag_high,
        })
    }

    /// Whether the project has been written to (or opened from) a file.
    pub fn bound(&self) -> bool {
        self.disk.is_some()
    }

    /// Make the opened project read-only for the unknown words found on open
    /// ([`crate::disk::DiskProject::refuse_unknown_words`]).
    pub fn refuse_unknown_words(&mut self, words: Vec<ecad_model::document::strict::UnknownWord>) {
        if let Some(d) = self.disk.as_mut() {
            d.refuse_unknown_words(words);
        }
    }

    /// The copying of the file ([`crate::project::FileCopy`]), if there is one.
    pub fn file_copy(&self) -> Option<crate::project::FileCopy> {
        Some(self.disk.as_ref()?.project().file_copy())
    }

    /// The check of the history the project was opened past ([`crate::project::HistoryCheck`]), if there is any.
    pub fn history_check(&self) -> Option<crate::project::HistoryCheck> {
        self.disk.as_ref()?.project().history_check()
    }

    /// Write nothing more to the file: its history is damaged ([`crate::disk::DiskProject::refuse_damaged_history`]).
    pub fn refuse_damaged_history(&mut self) {
        if let Some(d) = self.disk.as_mut() {
            d.refuse_damaged_history();
        }
    }

    /// Write nothing more to a file whose damage stopped the storage engine ([`crate::disk::DiskProject::refuse_if_stopped`]).
    pub fn refuse_if_stopped(&mut self) -> bool {
        self.disk.as_mut().is_some_and(|d| d.refuse_if_stopped())
    }

    /// Whether the history of the file was found damaged.
    pub fn history_damaged(&self) -> bool {
        self.disk.as_ref().is_some_and(|d| d.history_damaged())
    }

    /// Whether somebody else changed the file while its drive was away ([`crate::disk::DiskProject::taken`]).
    pub fn taken(&self) -> bool {
        self.disk.as_ref().is_some_and(|d| d.taken())
    }

    /// The file, to be opened again after a write of it failed ([`crate::disk::DiskProject::again`]).
    pub fn again(&self) -> Option<crate::disk::DiskAgain> {
        self.disk.as_ref()?.again()
    }

    /// The file was opened again, or could not be ([`crate::disk::DiskProject::back`]).
    ///
    /// # Errors
    /// No file, or it cannot be written now.
    pub fn back(&mut self, ledger: &mut Ledger, back: Result<crate::disk::DiskBack, crate::disk::DiskError>) -> Result<(), BindingError> {
        Ok(self.disk.as_mut().ok_or(BindingError::NoFileYet)?.back(ledger, back)?)
    }

    /// The bound file and its writer lock, for what is written beside it.
    pub fn lock(&self) -> Option<(&std::path::Path, &std::sync::Arc<ecad_store::WriterLock>)> {
        self.disk.as_ref().and_then(|d| Some((d.path(), d.lock()?)))
    }

    /// Where the file stands.
    pub fn status(&self) -> FileStatus {
        let Some(d) = &self.disk else { return FileStatus::default() };
        FileStatus {
            path: Some(d.path().display().to_string()),
            display_name: d.path().file_name().map(|f| f.to_string_lossy().into_owned()),
            read_only: d.read_only().map(ToString::to_string),
            open_elsewhere: matches!(d.read_only(), Some(crate::disk::ReadOnly::Locked { .. })),
            unconfirmed: d.unconfirmed(),
        }
    }

    /// Save to the bound file.
    ///
    /// # Errors
    /// No file yet, or the save failed.
    pub fn save(&mut self, ledger: &mut Ledger) -> Result<(), BindingError> {
        let d = self.disk.as_mut().ok_or(BindingError::NoFileYet)?;
        d.save(ledger).map(|_| ()).map_err(BindingError::Disk)
    }

    /// Make a save of the bound file, to be written on any thread and then told to [`Binding::finish_save`]; see
    /// [`crate::disk::DiskProject::prepare_save`].
    ///
    /// # Errors
    /// No file yet, or the save could not be made.
    pub fn prepare_save(&mut self, ledger: &mut Ledger) -> Result<crate::disk::DiskSave, BindingError> {
        Ok(self.disk.as_mut().ok_or(BindingError::NoFileYet)?.prepare_save(ledger)?)
    }

    /// The save `written` is in the file.
    ///
    /// # Errors
    /// No file, or `ledger` is not the one it was made from.
    pub fn finish_save(&mut self, ledger: &mut Ledger, written: crate::disk::DiskWritten) -> Result<(), BindingError> {
        self.disk.as_mut().ok_or(BindingError::NoFileYet)?.finish_save(ledger, written)?;
        Ok(())
    }

    /// Make a Save As `path` (already normalised), keeping `project`'s ID, to be written on any thread
    /// ([`crate::disk::DiskCopy::write`]) and then told to [`Binding::take_copy`]. The bound file is not to be written
    /// until then.
    pub fn copy_as(&self, path: &str, project: ProjectId, ledger: &Ledger, writer: &str, created_ms: Option<u64>) -> crate::disk::DiskCopy {
        let p = std::path::Path::new(path);
        match &self.disk {
            Some(d) => d.copy_as(p, ledger, created_ms, writer),
            None => crate::disk::DiskCopy::first(p, project, ledger, created_ms, writer),
        }
    }

    /// Bind to the file a Save As wrote ([`crate::disk::DiskCopied::take`]), and let go of the one before. Also whether
    /// the new file is without the earlier history, `ledger` then being replaced.
    ///
    /// # Errors
    /// `ledger` is not the project the copy was made of; the previous binding is kept.
    pub fn take_copy(&mut self, ledger: &mut Ledger, copied: crate::disk::DiskCopied) -> Result<Taken, BindingError> {
        let taken = copied.take(ledger)?;
        let before = self.disk.replace(Box::new(taken.file));
        let written = match taken.unconfirmed {
            None => Written::Confirmed,
            Some(e) => Written::Unconfirmed(crate::disk::DiskError::Unconfirmed(e).to_string()),
        };
        Ok(Taken { written, history_lost: taken.history_lost, before })
    }

    /// Let go of the file and its writer lock (the project was closed).
    pub fn release(&mut self) {
        self.disk = None;
    }

    /// The writer lock file, while the project holds it.
    pub fn lock_file(&self) -> Option<String> {
        self.disk.as_ref().and_then(|d| d.lock_file()).map(|p| p.display().to_string())
    }

    /// The version 2 file's facts (copies, for the debugger's Storage view; no file access).
    pub fn storage(&self) -> Option<StorageFacts> {
        self.disk.as_ref().map(|d| StorageFacts::of(d.project()))
    }

    /// The recovery journal beside the bound file, while this session may write the file (it
    /// holds the writer lock and the file is not read-only).
    pub fn journal_path(&self) -> Option<std::path::PathBuf> {
        self.disk.as_ref().filter(|d| d.read_only().is_none()).map(|d| crate::journal::beside(d.path()))
    }

    /// The recovery journal beside the bound file, whether or not this session may write it.
    pub fn journal_beside(&self) -> Option<std::path::PathBuf> {
        self.disk.as_ref().map(|d| crate::journal::beside(d.path()))
    }

    /// Whether this session may write the bound file.
    pub fn writable(&self) -> bool {
        self.disk.as_ref().is_some_and(|d| d.read_only().is_none())
    }

    /// Whether the last Save As is not confirmed durable yet; the next write confirms it.
    pub fn unconfirmed(&self) -> bool {
        self.disk.as_ref().is_some_and(|d| d.unconfirmed())
    }

    /// The bound file's head, as a recovery journal must continue it. The file is not read: it may be away.
    pub fn journal_head(&self) -> Option<crate::journal::FileHead> {
        self.disk.as_ref().map(|d| {
            let p = d.project();
            let (seq, chain) = p.head();
            crate::journal::FileHead { project: p.project_id(), branch: p.branch().0, seq, chain, names: p.names().clone() }
        })
    }

    /// The bound file's database, for the debugger's on-request reads (table sizes, branches,
    /// versions). Reads only.
    pub fn store(&self) -> Option<std::sync::Arc<crate::Store>> {
        self.disk.as_ref().map(|d| d.project().store().clone())
    }

    /// The project in the bound file (its branches and history).
    pub fn project(&self) -> Option<&crate::Project> {
        self.disk.as_deref().map(|d| d.project())
    }

    /// The project in the bound file, for branch actions.
    pub fn project_mut(&mut self) -> Option<&mut crate::Project> {
        self.disk.as_deref_mut().map(|d| d.project_mut())
    }
}
