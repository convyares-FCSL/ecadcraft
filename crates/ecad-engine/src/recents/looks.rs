//! A look at a project file from outside, for Home: is it there, does ECAD keep work the file did not get, are there daily
//! copies of it. The project itself is never opened, and nothing beside it is changed but a lock file that a stopped
//! session left ([`open_somewhere`]).
//!
//! # Semantics
//! - **Each file on a thread of its own**, one look at a time ([`Looks`]): a drive that does not answer holds only its own
//!   files' looks.
//! - **Gone** is only what the system says is not there. A file it will not let ECAD see is not called gone.
//! - **Work kept** is a journal with something in it ([`ecad_file::journal`]) of a project no session has open. What it
//!   holds that the file has not is known only once the project is opened, so nobody is told how much it is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use ecad_file::journal;
use ecad_model::ProjectId;
use ecad_store::WriterLock;
use ecad_store::disk::{self, LockAttempt};

/// What to look for.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub file: PathBuf,
    /// The project it is, when that is known: ECAD's settings folder may keep its work too.
    pub project: Option<ProjectId>,
    /// The program's settings folder.
    pub settings: Option<PathBuf>,
    /// The folders with daily copies.
    pub copies: Vec<PathBuf>,
}

/// Work ECAD keeps that did not get into the project's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// It is put back when the project is opened.
    Kept,
    /// It cannot be read, whole or in part.
    Unsure,
}

/// What a look found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    /// The file is not there.
    pub gone: bool,
    pub work: Option<Work>,
    /// There is a daily copy of it.
    pub copies: bool,
}

/// Whether the system says that nothing is at `path`.
fn gone(path: &Path) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    disk::len(path).is_err_and(|e| matches!(e.kind(), NotFound | NotADirectory))
}

/// Look at one file, now.
#[must_use]
pub fn look(a: &Ask) -> Found {
    let beside = journal::beside(&a.file);
    let away = a.settings.as_deref().zip(a.project).map(|(dir, id)| journal::untitled(dir, id));
    let gone = gone(&a.file);
    let work = (!gone && !open_somewhere(&a.file)).then(|| std::iter::once(&beside).chain(&away).filter_map(|j| work_in(j)).max_by_key(|w| *w as u8));
    Found { gone, work: work.flatten(), copies: a.copies.iter().any(|all| !crate::copies::copies_of(all, &a.file).is_empty()) }
}

/// The work in the journal at `path`; `None` when there is none, or it has only its first line.
pub(super) fn work_in(path: &Path) -> Option<Work> {
    let len = disk::len(path).ok()?;
    let head = disk::read_up_to(path, len.min(4096)).ok()?;
    if head.iter().all(|b| *b == 0) {
        return None;
    }
    let line = head.iter().position(|b| *b == b'\n').map(|i| i as u64 + 1);
    match journal::read_header(path) {
        Ok(_) if line == Some(len) => None,
        Ok(_) => Some(Work::Kept),
        Err(_) => Some(Work::Unsure),
    }
}

/// Whether a session has the file at `path` open, by its lock. With no lock file there is none, and none is made. The lock
/// file of a session that ended without closing it is let go of, as opening the project does.
fn open_somewhere(path: &Path) -> bool {
    disk::is_file(&disk::lock_path(path)) && !matches!(WriterLock::try_acquire(path, "ecad home"), Ok(LockAttempt::Acquired { .. }))
}

/// The kept work of a project that never had a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfiled {
    /// Its journal in the settings folder.
    pub journal: PathBuf,
    /// The title in its project info; empty when it has none.
    pub title: String,
    /// When it was last changed, milliseconds since 1970; 0 when that is not known.
    pub worked_ms: u64,
    /// How many pages it has.
    pub pages: usize,
}

/// The projects that never had a file ECAD keeps the work of, in the settings folder `settings`, and no session has open:
/// the one changed last first. Each is read through for its title.
#[must_use]
pub fn without_file(settings: &Path) -> Vec<Unfiled> {
    let all = disk::files_newest_first(&settings.join(journal::RECOVERY_FOLDER), journal::SUFFIX).unwrap_or_default();
    let mut found: Vec<Unfiled> = all
        .into_iter()
        .filter_map(|path| {
            let header = journal::read_header(&path).ok().filter(|h| h.base_seq == 0)?;
            if work_in(&path) != Some(Work::Kept) || open_somewhere(&path) {
                return None;
            }
            let kept = journal::read_untitled(&path, header.project).ok().flatten()?;
            let worked_ms = kept.changed_ms(&path);
            let (ledger, _) = ecad_model::Ledger::replay_prefix(kept.txs, 0);
            let title = ecad_electrical::pages::frames::project_text(ledger.document(), "title").unwrap_or_default();
            Some(Unfiled { journal: path, title, worked_ms, pages: ledger.document().pages().len() })
        })
        .collect();
    found.sort_by_key(|u| std::cmp::Reverse(u.worked_ms));
    found
}

/// What the journals of projects with no file in the settings folder `settings` hold beside the work [`without_file`] names (`work`):
/// those that another session has open, and what is to be said of those with nothing to go on with, which are seen to here.
fn others(settings: &Path, work: &[Unfiled]) -> (Vec<PathBuf>, Vec<String>) {
    use crate::project::journal::{NotGiven, untitled_journal, untitled_names};
    let (mut in_use, mut said) = (Vec::new(), Vec::new());
    for (path, _) in untitled_names(settings) {
        // One that continues a file is read when that file is opened.
        if work.iter().any(|u| u.journal == path) || journal::read_header(&path).is_ok_and(|h| h.base_seq != 0) {
            continue;
        }
        match untitled_journal(&path) {
            Ok(_) => {}
            Err(NotGiven::InUse) => in_use.push(path),
            Err(NotGiven::NoWork(why)) => said.extend(why),
        }
    }
    (in_use, said)
}

/// The project in the file at `path`, which is only read.
///
/// # Errors
/// It does not open as a project.
pub fn project_at(path: &Path) -> Result<ProjectId, crate::ProjectFileError> {
    let path = crate::file::normalize_resolved(path)?;
    Ok(ecad_file::binding::Binding::open_read_only(&path, 0, "ecad home")?.project)
}

#[derive(Debug)]
enum Told {
    File(PathBuf, Found),
    Names(Vec<(PathBuf, u64)>),
    WithoutFile(Vec<Unfiled>, Vec<PathBuf>, Vec<String>),
}

/// What the looks found since they were last asked.
#[derive(Debug, Default)]
pub struct News {
    pub files: BTreeMap<PathBuf, Found>,
    /// [`untitled_names`](crate::project::journal::untitled_names), when that was asked.
    pub names: Option<Vec<(PathBuf, u64)>>,
    /// [`without_file`], when that was asked.
    pub without_file: Option<Vec<Unfiled>>,
    /// With it: the journals of such projects that another session has open, and lines about those that cannot be used.
    pub in_use: Vec<PathBuf>,
    pub said: Vec<String>,
}

/// The looks under way and what they found.
#[derive(Debug)]
pub struct Looks {
    tell: Sender<Told>,
    told: Receiver<Told>,
    under_way: BTreeSet<PathBuf>,
    /// How many looks into the settings folder have not come back.
    in_settings: usize,
}

impl Default for Looks {
    fn default() -> Self {
        let (tell, told) = channel();
        Looks { tell, told, under_way: BTreeSet::new(), in_settings: 0 }
    }
}

impl Looks {
    /// Look at `a.file` in the background, unless a look at it has not come back yet; `wake` is called there once
    /// [`Self::take`] has what was found.
    pub fn ask(&mut self, a: Ask, wake: impl FnOnce() + Send + 'static) {
        if !self.under_way.insert(a.file.clone()) {
            return;
        }
        let file = a.file.clone();
        if !self.start(wake, move || Told::File(a.file.clone(), look(&a))) {
            self.under_way.remove(&file);
        }
    }

    /// Count the projects that never had a file by the names of their journals, in the background. None is opened.
    pub fn find_names(&mut self, settings: PathBuf, wake: impl FnOnce() + Send + 'static) {
        self.in_settings += usize::from(self.start(wake, move || Told::Names(crate::project::journal::untitled_names(&settings))));
    }

    /// Read the projects that never had a file ([`without_file`]) in the background, and see to their journals that hold no work.
    pub fn find_without_file(&mut self, settings: PathBuf, wake: impl FnOnce() + Send + 'static) {
        self.in_settings += usize::from(self.start(wake, move || {
            let work = without_file(&settings);
            let (in_use, said) = others(&settings, &work);
            Told::WithoutFile(work, in_use, said)
        }));
    }

    /// Whether a thread for `job` was started.
    fn start(&self, wake: impl FnOnce() + Send + 'static, job: impl FnOnce() -> Told + Send + 'static) -> bool {
        let tell = self.tell.clone();
        let run = move || {
            if tell.send(job()).is_ok() {
                wake();
            }
        };
        std::thread::Builder::new().name("ecad-look".into()).spawn(run).is_ok()
    }

    /// What was found since the last call.
    pub fn take(&mut self) -> News {
        let mut news = News::default();
        for told in self.told.try_iter() {
            match told {
                Told::File(file, found) => {
                    self.under_way.remove(&file);
                    news.files.insert(file, found);
                }
                Told::Names(n) => {
                    self.in_settings = self.in_settings.saturating_sub(1);
                    news.names = Some(n);
                }
                Told::WithoutFile(n, in_use, said) => {
                    self.in_settings = self.in_settings.saturating_sub(1);
                    news.without_file = Some(n);
                    news.in_use = in_use;
                    news.said.extend(said);
                }
            }
        }
        news
    }

    /// Wait until every look has come back, at most `most` (tests; the window never waits): what was found.
    pub fn settle(&mut self, most: Duration) -> News {
        let end = Instant::now() + most;
        let mut news = self.take();
        while (!self.under_way.is_empty() || self.in_settings > 0) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(2));
            let more = self.take();
            news.files.extend(more.files);
            news.names = more.names.or(news.names);
            if more.without_file.is_some() {
                (news.without_file, news.in_use) = (more.without_file, more.in_use);
            }
            news.said.extend(more.said);
        }
        news
    }
}
