//! The libraries of this computer, those a person opened and those installed with the program: read beside the window, and what of each is offered to pick from.
//!
//! # Semantics
//! - **A [`Shelf`] belongs to the computer, not to a project.** Which files are on it and which groups of each are turned off stand in
//!   [`FILE_NAME`] in the folder of the person's settings. It is read again before each change, so two windows keep each other's.
//! - **Reading holds nobody up.** [`Shelf::look`] goes through the files on a thread of its own; what was read before stays until the new
//!   is there. A file whose size and time are as they were is not read, and one whose bytes are the same is not taken apart again.
//! - **Nobody holds the file open.** Its bytes are copied to [`COPIES`], named by their hash, and the library is read from there. When the
//!   file can't be reached, that copy is used ([`State::Away`]).
//! - **A library that can't be used says why** ([`State::Unreadable`]) and offers nothing. It never stops another one, nor a project, which
//!   has copies of its own.
//! - **ISO and its base come with the program.** They have one place on the shelf, and can't be taken off.
//! - **ISO is offered where it is the standard, or below it.** In a project that does not stand on it ([`ecad_model::Document::stands_on_iso`]) it
//!   is a library as any other, and is offered once a person turned it on for such projects.
//! - **Installed libraries** are the files of one folder that came with the program ([`installed_with`]): what is in it is listed, and nothing
//!   is ever written there, so no copy is kept of them. What is offered of each is this computer's, kept by the name of its file; until
//!   somebody says, it is as [`INSTALLED`] in the folder says.
//! - **One that is installed and opened too, by its ID, is listed once:** the newer version, the installed one when they are as new, and it says
//!   which was passed over ([`Listed::instead_of`]). What is offered of it goes for both, so a newer file changes nothing of that.
//! - What a group is turned off for is the lists to pick from alone: no drawing changes.
//!
//! Excluded: what a symbol becomes in a project (`ecad_electrical::symbols::taken`), and the library's file (`ecad-library`).

pub mod commands;
pub mod parts;
mod read;
pub mod standard;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ecad_electrical::symbols::{STARTER_LIBRARY, project::search_finds};
use ecad_model::{DefinitionId, LibraryId, Word as _};
use ecad_store::{disk, limit};
use serde::{Deserialize, Serialize};

use crate::ProjectError;
use crate::cables::views::Settings;

pub use ecad_library::contents::Header;
pub use ecad_library::findings::{Finding, Place};
pub use read::{Group, Holds, Layer, LibrarySymbol, Read};

/// The file in the settings folder that says which libraries were opened.
pub const FILE_NAME: &str = "libraries.json";
const FORMAT: &str = "ecad-libraries/1";
const MAX_FILE: u64 = 1024 * 1024;
/// The folder in the settings folder with the last good copy of each.
pub const COPIES: &str = "libraries";
/// The folder of the libraries installed with the program.
pub const INSTALLED_FOLDER: &str = "libraries";
/// The file in it that says whether they are offered before somebody chose; with none they are.
pub const INSTALLED: &str = "installed.json";
const INSTALLED_FORMAT: &str = "ecad-installed-libraries/1";
/// The most libraries on a shelf.
pub const MOST: usize = 64;
/// How many searches are remembered: one for each list that is searched.
const SEARCHES: usize = 4;

/// What [`FILE_NAME`] says.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    format: String,
    /// The groups of ISO that are not offered in a project that stands on it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    iso_off: BTreeSet<Group>,
    /// The groups of ISO that are offered in a project that does not stand on it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    iso_beside: BTreeSet<Group>,
    /// The groups that are not offered of a library installed with the program, by the name of its file. One that is not here is as it came.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    installed: BTreeMap<String, BTreeSet<Group>>,
    #[serde(default)]
    libraries: Vec<KeptFile>,
}

/// What [`INSTALLED`] says.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InstalledFile {
    format: String,
    offered: bool,
}

/// What is in the folder of the installed libraries.
#[derive(Debug, Clone, Default, PartialEq)]
struct Installed {
    files: Vec<PathBuf>,
    /// They are not offered until somebody says so.
    off: bool,
}

impl Default for Kept {
    fn default() -> Self {
        Kept { format: FORMAT.into(), iso_off: BTreeSet::new(), iso_beside: BTreeSet::new(), installed: BTreeMap::new(), libraries: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptFile {
    file: PathBuf,
    /// The hash of its last good copy, which is the copy's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    copy: Option<String>,
    /// The ID it had then, which says what of a project came from it while it can't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<LibraryId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    off: BTreeSet<Group>,
}

/// How a library on the shelf is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// It is being read for the first time.
    Reading,
    /// It is as its file is.
    UpToDate,
    /// Its file can't be reached: the last good copy is used.
    Away,
    /// It can't be used.
    Unreadable(Why),
}

/// Why a library can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// Its file can't be reached, and there is no copy of it.
    Gone,
    /// The library of that name on the shelf has the same ID.
    SameAs(String),
    /// In the words of the reader.
    Said(String),
}

impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Why::Gone => f.write_str("its file can't be reached, and there is no copy of it yet"),
            Why::SameAs(name) => write!(f, "{name} has the same ID and is open already"),
            Why::Said(why) => f.write_str(why),
        }
    }
}

/// A library on the shelf.
#[derive(Debug, Clone)]
pub struct Listed {
    /// Its file; `None` for ISO, which is in the program.
    pub file: Option<PathBuf>,
    pub state: State,
    /// The size of the file, when it was last reached.
    pub size: Option<u64>,
    /// Its groups that are not offered.
    pub off: BTreeSet<Group>,
    /// The ID it had when it was last read.
    known: Option<LibraryId>,
    /// What it holds; `None` while it can't be used.
    pub read: Option<Arc<Read>>,
    /// Its file was installed with the program.
    pub installed: bool,
    /// The same library from the other place, which is not used as this one is newer, or as new.
    pub instead_of: Option<Other>,
}

/// A library file that is passed over for another with the same ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Other {
    pub file: PathBuf,
    pub version: String,
    pub installed: bool,
}

impl Listed {
    /// What it is called: its name, or that of its file when it can't be read.
    #[must_use]
    pub fn name(&self) -> String {
        let file = || self.file.as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        self.read.as_ref().map(|r| r.header.name.clone()).or_else(file).unwrap_or_default()
    }

    /// Who it is, when it can be read.
    #[must_use]
    pub fn header(&self) -> Option<&Header> {
        self.read.as_ref().map(|r| &r.header)
    }

    /// Its ID; of one that can't be read, the ID it had when it could.
    #[must_use]
    pub fn id(&self) -> Option<LibraryId> {
        self.header().map(|h| h.id).or(self.known)
    }

    /// Whether `group` of it is offered to pick from.
    #[must_use]
    pub fn offers(&self, group: Group) -> bool {
        !self.off.contains(&group) && self.read.as_ref().is_some_and(|r| r.groups.iter().any(|(g, _)| *g == group))
    }

    /// What of it was left out, as far as the findings are kept.
    #[must_use]
    pub fn left_out(&self) -> &[Finding] {
        self.read.as_ref().map_or(&[], |r| &r.left_out)
    }
}

/// How large a file was and when it was changed.
type Stamp = (u64, Option<std::time::SystemTime>);

#[derive(Debug, Default)]
struct Inner {
    /// ISO first, then the installed ones, then the others in the order they were opened.
    every: Arc<Vec<Listed>>,
    /// Those of `every` that are shown and used: a library that is there twice only once.
    listed: Arc<Vec<Listed>>,
    /// The groups of ISO that are offered in a project that does not stand on it.
    iso_beside: BTreeSet<Group>,
    installed: Installed,
    /// The folder of the installed ones could not be read, and that was said.
    installed_said: bool,
    /// The stamp each file had when it was last read, by its path.
    stamps: std::collections::BTreeMap<PathBuf, Stamp>,
    /// Moves with every change of `listed`.
    serial: u64,
    /// The thread is at work.
    reading: bool,
    /// It was asked for again meanwhile.
    again: bool,
    /// What could not be kept.
    said: Option<String>,
    /// What the last searches found, at the serial they were made at.
    found: Vec<(String, u64, Found)>,
    /// The same for parts.
    found_parts: Vec<(parts::PartQuery, u64, parts::FoundParts)>,
    searches: u64,
    /// Files taken apart since the program started.
    taken_apart: u64,
}

impl Inner {
    fn list(&mut self, every: Vec<Listed>) {
        self.listed = Arc::new(once_each(&every));
        self.every = Arc::new(every);
        self.serial += 1;
    }
}

/// `every` library, one that is installed and opened too in the version that is newer.
fn once_each(every: &[Listed]) -> Vec<Listed> {
    let same = |a: &Listed, b: &Listed| a.header().zip(b.header()).is_some_and(|(a, b)| a.id == b.id);
    let other = |l: &Listed| {
        let (file, version) = (l.file.clone()?, l.header()?.version.to_string());
        Some(Other { file, version, installed: l.installed })
    };
    let opened = |l: &&Listed| l.file.is_some() && !l.installed;
    let mut out = Vec::with_capacity(every.len());
    for l in every {
        if l.installed
            && let Some(by_hand) = every.iter().filter(opened).find(|o| same(l, o))
        {
            let newer = by_hand.header().zip(l.header()).is_some_and(|(hand, own)| hand.version > own.version);
            let (used, passed) = if newer { (by_hand, l) } else { (l, by_hand) };
            // What the person said of the one they opened goes for both.
            out.push(Listed { off: by_hand.off.clone(), instead_of: other(passed), ..used.clone() });
        } else if !(opened(&l) && every.iter().any(|o| o.installed && same(l, o))) {
            out.push(l.clone());
        }
    }
    out
}

/// The folder of the libraries installed with the program at `program`: beside it or, in a package of a Linux system, in `share` of the
/// folder that holds its `lib`. `None` when it came without one.
#[must_use]
pub fn installed_with(program: &Path) -> Option<PathBuf> {
    let beside = program.parent()?;
    let shared = beside.parent().and_then(Path::parent).map(|usr| usr.join("share").join("ecadcraft").join(INSTALLED_FOLDER));
    [Some(beside.join(INSTALLED_FOLDER)), shared].into_iter().flatten().find(|f| limit::own(|| disk::names_in(f)).is_ok())
}

/// What is in the folder `folder` of the installed libraries.
fn installed_in(folder: &Path) -> Result<Installed, ProjectError> {
    let said = |at: &Path, e: &dyn std::fmt::Display| ProjectError::refused(format!("{}: {e}", at.display()));
    let names = match disk::names_in(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Installed::default()),
        names => names.map_err(|e| said(folder, &e))?,
    };
    let is_library = |name: &str| Path::new(name).extension().is_some_and(|x| x.eq_ignore_ascii_case(ecad_library::file::ENDING));
    let of_kind = names.iter().filter(|(name, is)| matches!(is, disk::Named::File(_)) && is_library(name));
    let mut files: Vec<PathBuf> = of_kind.map(|(name, _)| folder.join(name)).collect();
    files.sort();
    files.truncate(MOST);
    let list = folder.join(INSTALLED);
    if !names.iter().any(|(name, _)| name == INSTALLED) {
        return Ok(Installed { files, off: false });
    }
    let text = disk::read_all(&list, MAX_FILE).map_err(|e| said(&list, &e))?;
    let read: InstalledFile = serde_json::from_slice(&text).map_err(|e| said(&list, &e))?;
    if read.format != INSTALLED_FORMAT {
        return Err(said(&list, &format!("it has the format {}, not {INSTALLED_FORMAT}", read.format)));
    }
    Ok(Installed { files, off: !read.offered })
}

/// The name `file` is kept by in [`Kept::installed`].
fn file_name(file: &Path) -> String {
    file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The symbols that a search found, in the order of the shelf.
pub type Found = Arc<Vec<Arc<LibrarySymbol>>>;

/// The libraries of this computer.
#[derive(Debug)]
pub struct Shelf {
    settings: Settings,
    /// The folder of the libraries installed with the program.
    installed: Option<PathBuf>,
    inner: Mutex<Inner>,
    /// Told when the thread has gone through the files.
    done: Condvar,
}

impl Shelf {
    /// The libraries that the settings in `settings` name; with no folder, those opened are kept for this run only. Nothing is read before
    /// [`Shelf::look`].
    #[must_use]
    pub fn new(settings: Settings) -> Arc<Shelf> {
        Shelf::with_installed(settings, None)
    }

    /// As [`Shelf::new`], with the libraries that were installed in the folder `installed` ([`installed_with`]).
    #[must_use]
    pub fn with_installed(settings: Settings, installed: Option<PathBuf>) -> Arc<Shelf> {
        let shelf = Shelf { settings, installed, inner: Mutex::default(), done: Condvar::new() };
        let kept = shelf.kept().unwrap_or_else(|e| {
            shelf.lock().said = Some(e.to_string());
            Kept::default()
        });
        shelf.put(&kept);
        Arc::new(shelf)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the file in the settings folder says; what is listed already when there is no folder.
    fn kept(&self) -> Result<Kept, ProjectError> {
        if self.settings.dir().is_none() {
            let listed = self.lock().every.clone();
            let installed = listed.iter().filter(|l| l.installed);
            let installed = installed.filter_map(|l| Some((file_name(l.file.as_deref()?), l.off.clone()))).collect();
            let of = |l: &Listed| Some(KeptFile { file: l.file.clone()?, copy: None, id: l.id(), off: l.off.clone() });
            let iso_off = listed.iter().find(|l| l.file.is_none()).map(|l| l.off.clone()).unwrap_or_default();
            let (iso_beside, listed) = (self.lock().iso_beside.clone(), listed.iter().filter(|l| !l.installed));
            return Ok(Kept { iso_off, iso_beside, installed, libraries: listed.filter_map(of).collect(), ..Kept::default() });
        }
        let Some(text) = self.settings.read_text(FILE_NAME, MAX_FILE)? else { return Ok(Kept::default()) };
        let kept: Kept = serde_json::from_str(&text).map_err(|e| ProjectError::refused(format!("{FILE_NAME} can't be read: {e}")))?;
        if kept.format != FORMAT {
            return Err(ProjectError::refused(format!("{FILE_NAME} has the format {}, not {FORMAT}", kept.format)));
        }
        Ok(kept)
    }

    /// Makes `change` in what is kept, and lists what comes of it. With no settings folder it holds for this run.
    fn change(&self, change: impl FnOnce(&mut Kept) -> Result<(), ProjectError>) -> Result<(), ProjectError> {
        let mut kept = self.kept()?;
        change(&mut kept)?;
        if self.settings.dir().is_some() {
            let text = serde_json::to_string_pretty(&kept).map_err(|e| ProjectError::refused(e.to_string()))?;
            self.settings.write_text(FILE_NAME, &text)?;
        }
        self.put(&kept);
        Ok(())
    }

    /// Lists what `kept` names, each with what is known of it already.
    fn put(&self, kept: &Kept) {
        let mut inner = self.lock();
        let known = inner.every.clone();
        let iso = known.iter().find(|l| l.file.is_none());
        let iso = Listed {
            file: None,
            state: iso.map_or(State::Reading, |l| l.state.clone()),
            size: None,
            off: kept.iso_off.clone(),
            known: None,
            read: iso.and_then(|l| l.read.clone()),
            installed: false,
            instead_of: None,
        };
        let one = |file: &PathBuf, off: BTreeSet<Group>, id: Option<LibraryId>, installed: bool| {
            let was = known.iter().find(|l| l.file.as_ref() == Some(file));
            Listed {
                file: Some(file.clone()),
                state: was.map_or(State::Reading, |l| l.state.clone()),
                size: was.and_then(|l| l.size),
                off,
                known: id,
                read: was.and_then(|l| l.read.clone()),
                installed,
                instead_of: None,
            }
        };
        let as_it_came = || if inner.installed.off { Group::ALL.iter().copied().filter(|g| g.offered()).collect() } else { BTreeSet::new() };
        let installed = inner.installed.files.iter().map(|file| {
            let off = kept.installed.get(&file_name(file)).cloned().unwrap_or_else(as_it_came);
            one(file, off, None, true)
        });
        let others = kept.libraries.iter().take(MOST).map(|k| one(&k.file, k.off.clone(), k.id, false));
        let every = std::iter::once(iso).chain(installed).chain(others).collect();
        inner.iso_beside.clone_from(&kept.iso_beside);
        inner.list(every);
    }

    /// Every library, ISO first.
    #[must_use]
    pub fn listed(&self) -> Arc<Vec<Listed>> {
        self.lock().listed.clone()
    }

    /// Every library as a project has them that stands on ISO, or does not (`on_iso`): what is offered of ISO differs.
    #[must_use]
    pub fn listed_for(&self, on_iso: bool) -> Arc<Vec<Listed>> {
        let inner = self.lock();
        let mut listed = inner.listed.clone();
        if !on_iso && let Some(iso) = Arc::make_mut(&mut listed).iter_mut().find(|l| l.file.is_none()) {
            iso.off = <Group as ecad_model::Word>::ALL.iter().copied().filter(|g| g.offered() && !inner.iso_beside.contains(g)).collect();
        }
        listed
    }

    /// Whether there may be another library than ISO: one is listed, or some can have been installed.
    #[must_use]
    pub fn has_files(&self) -> bool {
        self.installed.is_some() || self.listed().len() > 1
    }

    /// Moves when a library, what it holds or what is offered of it did.
    #[must_use]
    pub fn serial(&self) -> u64 {
        self.lock().serial
    }

    /// Whether files are being gone through.
    #[must_use]
    pub fn reading(&self) -> bool {
        self.lock().reading
    }

    /// What could not be kept, once.
    pub fn take_said(&self) -> Option<String> {
        self.lock().said.take()
    }

    /// How many files were taken apart, and how many searches went through the symbols, since it was made.
    #[must_use]
    pub fn work(&self) -> (u64, u64) {
        let inner = self.lock();
        (inner.taken_apart, inner.searches)
    }

    /// Goes through the files on a thread of its own: each that has changed is read. It returns at once.
    pub fn look(self: &Arc<Self>) {
        {
            let mut inner = self.lock();
            if std::mem::replace(&mut inner.reading, true) {
                inner.again = true;
                return;
            }
        }
        let shelf = self.clone();
        let run = move || {
            loop {
                // A fault in a reader must not leave the shelf waiting for good.
                let went = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| shelf.go_through()));
                let mut inner = shelf.lock();
                if went.is_err() {
                    inner.said = Some("A library could not be read: the reader stopped with an internal error.".into());
                }
                if went.is_ok() && std::mem::take(&mut inner.again) {
                    continue;
                }
                (inner.reading, inner.again) = (false, false);
                break;
            }
            shelf.done.notify_all();
        };
        if let Err(e) = std::thread::Builder::new().name("ecad-libraries".into()).spawn(run) {
            let mut inner = self.lock();
            (inner.reading, inner.said) = (false, Some(format!("The libraries can't be read now: {e}.")));
        }
    }

    /// Waits until the files are gone through, at most `timeout`; whether they are. For scripts and tests: a window never waits.
    pub fn wait(&self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        let mut inner = self.lock();
        while inner.reading {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            inner = self.done.wait_timeout(inner, left).map_or_else(|e| e.into_inner().0, |(inner, _)| inner);
        }
        true
    }

    /// Lists what is in the folder of the installed libraries now: the installer may have added one or taken one away.
    fn look_at_installed(&self, kept: &Kept) {
        let Some(folder) = &self.installed else { return };
        let found = installed_in(folder);
        let mut inner = self.lock();
        let failed = found.is_err();
        let found = found.unwrap_or_else(|e| {
            if !inner.installed_said {
                inner.said = Some(format!("The libraries installed with ECADCraft can't be read. {e}"));
            }
            Installed::default()
        });
        inner.installed_said = failed;
        if inner.installed != found {
            inner.installed = found;
            drop(inner);
            self.put(kept);
        }
    }

    /// Reads ISO once, and each file that has changed. The lock is never held while a disk is waited for.
    fn go_through(&self) {
        let kept = self.kept().unwrap_or_default();
        self.look_at_installed(&kept);
        let (listed, stamps) = {
            let inner = self.lock();
            (inner.every.clone(), inner.stamps.clone())
        };
        let copies = self.settings.dir().map(|d| d.join(COPIES));
        for l in listed.iter() {
            let Some(file) = &l.file else {
                if l.read.is_none() {
                    let read = read::iso();
                    self.found(None, None, read.as_ref().map(|_| State::UpToDate).unwrap_or_else(|e| State::Unreadable(e.clone())), read.ok());
                }
                continue;
            };
            // An installed one is read where it stands.
            let copies = copies.as_deref().filter(|_| !l.installed);
            let copy = kept.libraries.iter().filter(|_| !l.installed).find(|k| k.file == *file).and_then(|k| k.copy.clone());
            let stamp = read::stamp(file);
            if let Ok(now) = stamp
                && stamps.get(file) == Some(&now)
                && !matches!(l.state, State::Reading)
            {
                if l.state == State::Away {
                    self.found(Some(file), Some(now), State::UpToDate, l.read.clone());
                }
                continue;
            }
            let got = read::file(file, stamp.is_ok(), copy.as_deref(), copies, l.read.as_ref());
            if got.taken_apart {
                self.lock().taken_apart += 1;
            }
            let same = got.read.as_ref().and_then(|r| self.same_id(l, r.header.id));
            let (state, read) = match same {
                Some(name) => (State::Unreadable(Why::SameAs(name)), None),
                None => (got.state, got.read),
            };
            if let Some(r) = read.as_ref().filter(|r| copy.as_ref() != Some(&r.hash) && copies.is_some()) {
                self.keep_copy(file, r, copy.as_deref());
            }
            self.found(Some(file), stamp.ok(), state, read);
        }
        self.check_with_below();
    }

    /// Reads each library again that stands on another opened one, when that is not the one it was checked with: what it may say depends on
    /// what is below it.
    fn check_with_below(&self) {
        let every = self.lock().every.clone();
        for l in every.iter() {
            let (Some(file), Some(read)) = (&l.file, &l.read) else { continue };
            let below = self.below(read);
            if read.checked_with.iter().eq(below.iter().map(|b| &b.hash)) {
                continue;
            }
            let (state, again) = match read::with_below(read, &below) {
                Ok(read) => (l.state.clone(), Some(Arc::new(read))),
                Err(why) => (State::Unreadable(why), None),
            };
            self.lock().taken_apart += 1;
            self.found(Some(file), None, state, again);
        }
    }

    /// The opened libraries that `read` stands on, the nearest first.
    fn below(&self, read: &Read) -> Vec<Arc<Read>> {
        let listed = self.listed();
        let at = |id: LibraryId| listed.iter().filter(|l| l.file.is_some()).filter_map(|l| l.read.clone()).find(|r| r.header.id == id);
        let chain = std::iter::successors(read.header.stands_on.and_then(at), |r| r.header.stands_on.and_then(at));
        chain.take(ecad_model::objects::library::MAX_LAYERS).collect()
    }

    /// The library before `this` on the shelf that has the ID `id`. An installed one and one that was opened may have the same
    /// ([`once_each`]).
    fn same_id(&self, this: &Listed, id: LibraryId) -> Option<String> {
        if let Some(own) = ecad_iso::libraries().unwrap_or_default().iter().find(|l| l.header().id == id) {
            return Some(own.header().name.clone());
        }
        let every = self.lock().every.clone();
        let before = every.iter().take_while(|l| l.file != this.file).filter(|l| l.installed == this.installed);
        before.into_iter().find(|l| l.header().is_some_and(|h| h.id == id)).map(Listed::name)
    }

    /// Keeps that the last good copy of `file` is that of `read`, and takes away the one before when no other library has it.
    fn keep_copy(&self, file: &Path, read: &Read, before: Option<&str>) {
        let r = self.change(|k| {
            if let Some(l) = k.libraries.iter_mut().find(|l| l.file == file) {
                (l.copy, l.id) = (Some(read.hash.clone()), Some(read.header.id));
            }
            Ok(())
        });
        match r {
            Ok(()) => self.let_go(before),
            Err(e) => self.lock().said = Some(e.to_string()),
        }
    }

    /// Deletes the copy `hash`, when nothing on the shelf has it.
    fn let_go(&self, hash: Option<&str>) {
        let (Some(hash), Some(dir)) = (hash, self.settings.dir()) else { return };
        let used = self.kept().map_or(true, |k| k.libraries.iter().any(|l| l.copy.as_deref() == Some(hash)));
        if !used {
            // One that another window has open stays; it is in nobody's way.
            let _ = disk::remove_file(&read::copy_at(&dir.join(COPIES), hash));
        }
    }

    /// Lists what was found of `file`, when it is still on the shelf.
    fn found(&self, file: Option<&Path>, stamp: Option<Stamp>, state: State, read: Option<Arc<Read>>) {
        let mut inner = self.lock();
        if let (Some(file), Some(stamp)) = (file, stamp) {
            inner.stamps.insert(file.to_path_buf(), stamp);
        }
        let mut listed = Vec::clone(&inner.every);
        let Some(l) = listed.iter_mut().find(|l| l.file.as_deref() == file) else { return };
        let same = match (&l.read, &read) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same && l.state == state {
            return;
        }
        l.size = stamp.map(|s| s.0).or(l.size);
        (l.state, l.read) = (state, read);
        inner.list(listed);
    }

    /// Puts the library file `file` on the shelf and has it read. One that is there is read again. Its path as it is listed.
    ///
    /// # Errors
    /// The shelf is full, or it can't be kept.
    pub fn open(self: &Arc<Self>, file: &Path) -> Result<PathBuf, ProjectError> {
        if !file.is_absolute() {
            return Err(ProjectError::refused("Name the library file with its whole path."));
        }
        if let Some(folder) = &self.installed
            && file.parent().is_some_and(|parent| disk::same_path(parent, folder))
        {
            self.try_again(file);
            return Ok(file.to_path_buf());
        }
        let mut at = file.to_path_buf();
        self.change(|k| {
            if let Some(l) = k.libraries.iter().find(|l| disk::same_path(&l.file, file)) {
                at.clone_from(&l.file);
                return Ok(());
            }
            if k.libraries.len() >= MOST {
                return Err(ProjectError::refused(format!("There are {MOST} libraries open. Remove one first.")));
            }
            k.libraries.push(KeptFile { file: file.to_path_buf(), copy: None, id: None, off: BTreeSet::new() });
            Ok(())
        })?;
        self.try_again(&at);
        Ok(at)
    }

    /// Has `file` read again, whether it looks changed or not.
    pub fn try_again(self: &Arc<Self>, file: &Path) {
        self.lock().stamps.remove(file);
        self.look();
    }

    /// Takes the library of `file` off the shelf. Its file stays where it is, and so does what projects took from it. Of one that is
    /// installed and opened too, the opened one goes.
    ///
    /// # Errors
    /// It is not there, it was only installed, or it can't be kept.
    pub fn remove(&self, file: &Path) -> Result<(), ProjectError> {
        let listed = self.listed();
        let installed = listed.iter().find(|l| l.installed && l.file.as_deref() == Some(file));
        let file = match installed.map(|l| &l.instead_of) {
            None => file,
            Some(Some(opened)) => &opened.file,
            Some(None) => {
                let why = "It was installed with ECADCraft and can't be removed here. Turn off what it offers instead.";
                return Err(ProjectError::refused(why));
            }
        };
        let mut copy = None;
        self.change(|k| {
            let at = k.libraries.iter().position(|l| l.file == file).ok_or_else(|| ProjectError::refused("That library is not open."))?;
            copy = k.libraries.remove(at).copy;
            Ok(())
        })?;
        self.lock().stamps.remove(file);
        self.let_go(copy.as_deref());
        Ok(())
    }

    /// Offers `group` of the library of `file` to pick from, or not; `None` is ISO, which is offered apart in projects that stand on it
    /// (`on_iso`) and in those that do not.
    ///
    /// # Errors
    /// The library is not there, the group is not one that is offered, or it can't be kept.
    pub fn offer(&self, file: Option<&Path>, group: Group, on: bool, on_iso: bool) -> Result<(), ProjectError> {
        if !group.offered() {
            return Err(ProjectError::refused("Nothing of that group is picked from a library yet."));
        }
        let not_open = || ProjectError::refused("That library is not open.");
        let listed = self.listed();
        let l = listed.iter().find(|l| l.file.as_deref() == file).ok_or_else(not_open)?;
        let set = |off: &mut BTreeSet<Group>| {
            if on {
                off.remove(&group)
            } else {
                off.insert(group)
            };
        };
        // One that is there twice is offered or not whichever of the two is used.
        let twin = l.instead_of.as_ref().map(|o| (&o.file, o.installed));
        let files: Vec<(&PathBuf, bool)> = l.file.iter().map(|f| (f, l.installed)).chain(twin).collect();
        self.change(|k| {
            if files.is_empty() && on_iso {
                set(&mut k.iso_off);
            } else if files.is_empty() && on {
                k.iso_beside.insert(group);
            } else if files.is_empty() {
                k.iso_beside.remove(&group);
            }
            for (file, installed) in files {
                if installed {
                    set(k.installed.entry(file_name(file)).or_insert_with(|| l.off.clone()));
                } else {
                    set(&mut k.libraries.iter_mut().find(|l| l.file == *file).ok_or_else(not_open)?.off);
                }
            }
            Ok(())
        })
    }

    /// Whether the built-in symbols, which are ISO's, are offered in a project that stands on ISO, or does not (`on_iso`).
    #[must_use]
    pub fn offers_iso_symbols(&self, on_iso: bool) -> bool {
        let inner = self.lock();
        if !on_iso {
            return inner.iso_beside.contains(&Group::Symbols);
        }
        inner.listed.iter().find(|l| l.file.is_none()).is_none_or(|l| !l.off.contains(&Group::Symbols))
    }

    /// The symbols offered, of the opened libraries, that `query` finds; all of them for an empty one. A ready size of another symbol is not among them; one
    /// that can be placed only by a project whose standard it is, is ([`LibrarySymbol::placed`]). The symbols are gone through once for
    /// a query, until a library changes.
    #[must_use]
    pub fn find(&self, query: &str) -> Found {
        let q = query.trim();
        let (listed, serial) = {
            let inner = self.lock();
            if let Some((_, _, found)) = inner.found.iter().find(|(x, at, _)| x == q && *at == inner.serial) {
                return found.clone();
            }
            (inner.listed.clone(), inner.serial)
        };
        let offered = listed.iter().filter(|l| l.file.is_some() && l.offers(Group::Symbols)).filter_map(|l| l.read.as_ref());
        let found: Found = Arc::new(
            offered.flat_map(|r| r.symbols.iter()).filter(|s| s.about.size_of.is_none() && search_finds(&s.definition, q)).cloned().collect(),
        );
        let mut inner = self.lock();
        inner.searches += 1;
        inner.found.retain(|(x, at, _)| x != q && *at == serial);
        if inner.found.len() >= SEARCHES {
            inner.found.remove(0);
        }
        inner.found.push((q.to_string(), serial, found.clone()));
        found
    }

    /// The symbol known by `id` in a project ([`ecad_electrical::symbols::taken::identity`]), offered or not.
    #[must_use]
    pub fn symbol(&self, id: DefinitionId) -> Option<Arc<LibrarySymbol>> {
        self.listed().iter().filter_map(|l| l.read.as_ref()).find_map(|r| r.by_id.get(&id).and_then(|i| r.symbols.get(*i)).cloned())
    }

    /// The symbol that `name` names: a library, by its ID or its short name, a colon and the symbol's key. `None` when `name` has no colon.
    ///
    /// # Errors
    /// No such library or symbol, two libraries of that name, or a library that can't be used.
    pub fn named(&self, name: &str) -> Option<Result<Arc<LibrarySymbol>, ProjectError>> {
        let (library, key) = name.trim().split_once(':')?;
        Some(self.library(library).and_then(|l| {
            let read = l.read.as_ref().ok_or_else(|| ProjectError::refused(format!("The library {} can't be used now.", l.name())))?;
            let found = read.symbols.iter().find(|s| s.about.key == key);
            found.cloned().ok_or_else(|| ProjectError::refused(format!("{} has no symbol \"{key}\".", l.name())))
        }))
    }

    /// The library that `name` names: its ID, its short name, its name, or its file.
    ///
    /// # Errors
    /// None or more than one is called so.
    pub fn library(&self, name: &str) -> Result<Listed, ProjectError> {
        let listed = self.listed();
        let is = |l: &&Listed| {
            let header = l
                .header()
                .is_some_and(|h| h.id.hex() == name.to_ascii_lowercase() || h.short.eq_ignore_ascii_case(name) || h.name.eq_ignore_ascii_case(name));
            header || l.file.as_deref().is_some_and(|f| f == Path::new(name) || f.file_name().is_some_and(|n| n == name))
        };
        let mut found = listed.iter().filter(is);
        match (found.next(), found.next()) {
            (Some(one), None) => Ok(one.clone()),
            (Some(_), Some(_)) => Err(ProjectError::refused(format!("More than one library is called \"{name}\": name it by its ID."))),
            (None, _) => Err(ProjectError::refused(format!("No library \"{name}\" is open on this computer."))),
        }
    }
}

impl ecad_model::SymbolsHere for Shelf {
    fn symbol(&self, symbol: DefinitionId) -> Option<Arc<ecad_model::Definition>> {
        self.symbol(symbol)?.standing()
    }

    fn offers_iso(&self) -> bool {
        self.offers_iso_symbols(false)
    }
}

/// How many things of each group the project `doc` took from `library`, and which, by name. Only symbols say where they came from.
#[must_use]
pub fn used(doc: &ecad_model::Document, library: LibraryId) -> Vec<Used> {
    use ecad_electrical::symbols::{catalogue, project, taken};
    let mut out: Vec<Used> = if library == STARTER_LIBRARY {
        let held = |d: &ecad_model::Definition| catalogue::built_in(d);
        let all: std::collections::BTreeMap<DefinitionId, (&'static str, u64, usize)> =
            doc.definitions().iter().filter_map(|(id, d)| held(d).map(|s| (s, *id))).fold(Default::default(), |mut all, (s, id)| {
                all.entry(s.id).or_insert((s.name, s.library_seq(), 0)).2 += doc.items_using(id).len();
                all
            });
        all.into_iter()
            .map(|(id, (name, version, placed))| Used { group: Group::Symbols, id, name: name.into(), version, placed, edited: false })
            .collect()
    } else {
        let of = project::project_symbols(doc).into_iter().filter(|v| taken::library_of(v.def) == Some(library));
        of.map(|v| Used {
            group: Group::Symbols,
            id: v.lineage,
            name: v.def.name.to_string(),
            version: v.def.derived_from.as_ref().or(v.def.origin.as_ref()).map_or(v.seq, |o| o.library_seq),
            placed: project::versions_of(doc, v.lineage).iter().map(|x| doc.items_using(x.id).len()).sum(),
            edited: v.def.derived_from.is_some(),
        })
        .collect()
    };
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    out
}

/// Something a project took from a library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    pub group: Group,
    pub id: DefinitionId,
    pub name: String,
    /// Its version when it was taken.
    pub version: u64,
    /// How often it stands on a page.
    pub placed: usize,
    /// It was changed in the project since.
    pub edited: bool,
}
