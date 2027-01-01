//! What stands behind Home's list of projects ([`crate::shell::home`] draws it): the list kept up to date with the open
//! project, the picture of the page each was left on, what a look at its file found, and what can be done to an entry.
//!
//! # Semantics
//! - The list is app state ([`crate::shell::state::Views::recent`]): Home is drawn from it at once and opens no project
//!   for it. A sample open to look at is not on it.
//! - **Last worked on** moves when the project is changed here, not when it is only looked at. A project not on the list
//!   yet goes on it when it is opened.
//! - A picture is made on a thread of its own ([`ecad_engine::recents::pictures`]): once a page has been shown a little,
//!   now and then while it is changed, when Home is opened over it and as the project closes.
//! - Pictures are read, and files looked at ([`ecad_engine::recents::looks`]), for the rows on screen and the newest only.
//! - **Taking a project off** touches the list and its picture, never the project.
//! - **Tidy the list** looks at every file on it once and takes off, after a question, those the system says are not there.
//! - **Rename** gives the project's file another name ([`ecad_engine::recents::rename`]); an open one is closed for it and opened again.
//! - **Find the file** takes only a file with the project's own ID.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ecad_canvas::view::wake::Wakes;
use ecad_electrical::pages::frames;
use ecad_engine::background::{At, Jobs};
use ecad_engine::recents::looks::{Ask, Found, Looks, News, Unfiled, Work};
use ecad_engine::recents::pictures::Pictures;
use ecad_engine::recents::rename::{self, RenameError};
use ecad_engine::{ProjectError, ProjectFileError};
use ecad_model::{PageId, ProjectId};
use ecad_text_macros::tr;
use eframe::egui;

use crate::error::AppError;
use crate::shell::app::{AfterClose, App};
use crate::shell::copies::Unread;
use crate::shell::state::Recent;

/// The folder of the pictures in the program's settings folder.
const FOLDER: &str = "pictures";
/// The width of a row's picture, in points.
pub(crate) const SMALL_W: f32 = 68.0;
/// How long a page is shown before its picture is made.
const SETTLED: Duration = Duration::from_secs(2);
/// How soon after the last picture the next is made of a page that goes on changing.
const DRAW_AGAIN: Duration = Duration::from_secs(20);
/// How soon a file on screen is looked at again.
const LOOK_AGAIN: Duration = Duration::from_secs(10);
/// How long **Tidy the list** waits for a file: a drive that does not answer by then keeps its projects on the list.
const ANSWERS: Duration = Duration::from_secs(5);
/// How long the program waits for the last picture as it ends.
const LAST: Duration = Duration::from_secs(2);

/// The page a picture is of, as it was after the change `head`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Mark {
    path: String,
    page: PageId,
    head: u64,
}

/// The open project as last noted on the list.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    path: String,
    head: u64,
}

/// A project's picture on Home, small and large.
pub(crate) enum Thumb {
    Asked,
    None,
    Here([egui::TextureHandle; 2]),
}

/// What a project picked on Home opens at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpensAt {
    Checks,
    /// Settings \u{25b8} Project info.
    Properties,
}

/// What Home knows beside the list.
#[derive(Default)]
pub(crate) struct Recents {
    seen: Option<Seen>,
    /// `None` until the first frame, then the pictures if this computer has a folder for them.
    pictures: Option<Option<Pictures>>,
    /// The last picture made, and when.
    drawn: Option<(Mark, Instant)>,
    /// The page shown whose picture is due, and since when it is shown.
    shown: Option<((String, PageId), Instant)>,
    thumbs: BTreeMap<String, Thumb>,
    looks: Looks,
    /// What the pictures and the looks wake the window with.
    wakes: Wakes,
    found: BTreeMap<String, Found>,
    asked: BTreeMap<String, Instant>,
    /// The journals of projects that never had a file, by name only, and when each was written, the newest first.
    pub(crate) unfiled: Vec<(PathBuf, u64)>,
    /// The projects in them, read once Recover is opened, and the journals another session has open.
    without_file: Option<Vec<Unfiled>>,
    in_use: Vec<PathBuf>,
    /// They were looked for since Home is shown.
    pub(crate) looked: bool,
    /// What the project being opened opens at, when that is not its page.
    pub(crate) opens_at: Option<OpensAt>,
    /// **Tidy the list**: the files whose look it waits for, and since when.
    tidying: Option<(Instant, BTreeSet<String>)>,
    /// The entry a file is looked for, in the app's own path dialog.
    pub(crate) looking_for: Option<String>,
    /// The file being compared with an entry's project.
    comparing: Jobs<Result<ProjectId, ProjectFileError>>,
    compared: Option<(String, String)>,
    comparison: u64,
}

/// Work ECAD keeps that is not in a file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Left {
    pub(crate) name: String,
    pub(crate) at: LeftIn,
    /// When it was last changed, milliseconds since 1970; 0 when that is not known.
    pub(crate) worked_ms: u64,
    pub(crate) pages: Option<usize>,
}

/// Where the work is from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LeftIn {
    /// A project on the list whose file did not get all of it.
    File { path: String, work: Work },
    /// A project that never had a file, by its journal.
    NoFile { journal: PathBuf, in_use: bool },
}

impl Left {
    /// The path of its file.
    pub(crate) fn path(&self) -> Option<&str> {
        match &self.at {
            LeftIn::File { path, .. } => Some(path),
            LeftIn::NoFile { .. } => None,
        }
    }

    /// What tells it from the others.
    pub(crate) fn key(&self) -> std::borrow::Cow<'_, str> {
        match &self.at {
            LeftIn::File { path, .. } => path.as_str().into(),
            LeftIn::NoFile { journal, .. } => journal.to_string_lossy(),
        }
    }
}

/// Why the project to be called `name` keeps its name.
fn rename_refused(name: &str, e: &RenameError) -> AppError {
    AppError::refused(match e {
        RenameError::Name(_) => tr!("shell.home.rename_no_name", name = name.trim().to_string()),
        RenameError::Character(c) => tr!("shell.home.rename_character", c = c.to_string()),
        RenameError::Taken(_) => tr!("shell.home.rename_taken", name = name.trim().to_string()),
        RenameError::Gone => tr!("shell.home.file_gone").to_string(),
        RenameError::Open => tr!("shell.home.rename_open").to_string(),
        RenameError::WorkKept => tr!("shell.home.rename_work_kept").to_string(),
        RenameError::Io(e) => tr!("shell.home.rename_failed", why = e.to_string()),
    })
}

/// What the open project is, for its entry and picture.
struct Open {
    path: String,
    project: String,
    head: u64,
    page: Option<PageId>,
    sheet: [u8; 3],
    past: bool,
}

impl App {
    /// The open project when it belongs on the list: it has a file and is no sample.
    ///
    /// # Errors
    /// It is busy, so nothing is known of it now.
    fn open_on_list(&mut self) -> Result<Option<Open>, ProjectError> {
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else { return Ok(None) };
        p.read(&mut self.cad.session, |p, _| {
            let path = p.path.clone().filter(|_| !p.display.sample)?;
            let c = p.display.sheet.sheet;
            let past = p.display.revision_view.is_some();
            Some(Open { path, project: p.id.hex(), head: p.ledger.head(), page: p.active_page(), sheet: [c.r, c.g, c.b], past })
        })
    }

    /// Bring the list, the pictures and the looks up to date. Called every frame.
    pub(crate) fn follow_recents(&mut self, ctx: &egui::Context) {
        let open = self.open_on_list();
        if let Ok(open) = &open {
            self.note_open(open.as_ref());
        }
        if !self.home_shown() {
            // Read again when Home is shown again.
            self.recents.thumbs.clear();
            self.recents.asked.clear();
            self.recents.looked = false;
        }
        let home = self.home_shown() && self.recents.thumbs.is_empty();
        if let Some(wait) = open.ok().flatten().and_then(|o| self.picture_of_page(&o, home)) {
            ctx.request_repaint_after(wait);
        }
        let news = self.recents.looks.take();
        self.take_found(ctx, news);
        self.follow_tidying(ctx);
        self.take_comparison(ctx);
    }

    /// Note the open project on the list.
    fn note_open(&mut self, open: Option<&Open>) {
        let Some(o) = open else {
            self.recents.seen = None;
            return;
        };
        let Some(st) = self.status() else { return };
        let was = self.recents.seen.replace(Seen { path: o.path.clone(), head: o.head });
        let worked = was.as_ref().is_some_and(|w| w.path == o.path && w.head != o.head);
        let now = || (crate::shell::host::host().now_ms)();
        let old = self.shell.views.recent_at(&o.path).cloned();
        let mut entry = old.clone().unwrap_or_else(|| Recent { path: o.path.clone(), worked_ms: now(), ..Recent::default() });
        if worked {
            entry.worked_ms = now();
        }
        entry.name = st.name;
        entry.project.clone_from(&o.project);
        entry.pages = st.pages;
        if st.unsaved == 0 && self.panel.checks.made_for() == Some(self.seen.project_serial) {
            let (all, errors) = self.checks_count();
            entry.checks = Some((errors, all.saturating_sub(errors)));
        }
        if was.is_none_or(|w| w.path != o.path || w.head != o.head)
            && let Some((number, customer, revision)) = self.read_doc(|doc| {
                let text = |key| frames::project_text(doc, key).unwrap_or_default();
                let newest = ecad_electrical::releases::revisions::issued(doc).first().map(|r| r.rev().to_string());
                (text(frames::PROJECT_NUMBER), text(frames::CUSTOMER), newest.unwrap_or_default())
            })
        {
            (entry.number, entry.customer, entry.revision) = (number, customer, Some(revision));
        }
        if let Some(row) = o.page.and_then(|a| self.panel.rows().iter().find(|r| r.id == a)) {
            entry.page = format!("{} {}", row.number, row.title).trim().to_string();
        }
        if old.as_ref() != Some(&entry) {
            for gone in self.shell.views.note_recent(entry) {
                self.forget_picture(&gone);
            }
        }
    }

    /// The pictures, or `None` on a computer with no folder for them. Pictures of files not on the list go the first time.
    fn pictures(&mut self) -> Option<&Pictures> {
        if self.recents.pictures.is_none() {
            let host = crate::shell::host::host();
            let made = host.settings.dir().and_then(|d| Pictures::new(d.join(FOLDER), host.keep_private));
            if let Some(p) = &made {
                p.only(self.shell.views.recent.iter().map(|r| PathBuf::from(&r.path)).collect());
            }
            self.recents.pictures = Some(made);
        }
        self.recents.pictures.as_ref()?.as_ref()
    }

    fn forget_picture(&mut self, path: &str) {
        self.recents.thumbs.remove(path);
        self.recents.found.remove(path);
        if let Some(p) = self.pictures() {
            p.forget(PathBuf::from(path));
        }
    }

    /// Have the picture of the page shown made when it is due, or `at_once`; how long until it is due otherwise.
    fn picture_of_page(&mut self, o: &Open, at_once: bool) -> Option<Duration> {
        let mark = Mark { path: o.path.clone(), page: o.page?, head: o.head };
        let shown = (mark.path.clone(), mark.page);
        if self.recents.shown.as_ref().is_none_or(|(s, _)| *s != shown) {
            self.recents.shown = Some((shown, Instant::now()));
        }
        if o.past || self.recents.drawn.as_ref().is_some_and(|(m, _)| *m == mark) {
            return None;
        }
        let since = self.recents.shown.as_ref().map_or(Duration::ZERO, |(_, at)| at.elapsed());
        let last = self.recents.drawn.as_ref().filter(|(m, _)| m.path == mark.path && m.page == mark.page).map(|(_, at)| at.elapsed());
        let wait = SETTLED.saturating_sub(since).max(last.map_or(Duration::ZERO, |l| DRAW_AGAIN.saturating_sub(l)));
        if !at_once && (!wait.is_zero() || self.cad.session.running.is_some()) {
            return Some(wait.max(Duration::from_millis(500)));
        }
        let page = self.cad.session.docs.iter().find(|d| self.cad.session.ext.owner_of(d.uid).is_some()).map(|d| d.doc.clone())?;
        self.pictures()?.draw(PathBuf::from(&mark.path), page, o.sheet);
        self.recents.thumbs.remove(&mark.path);
        self.recents.drawn = Some((mark, Instant::now()));
        None
    }

    /// The project is about to close: the page it is left on.
    pub(crate) fn picture_as_it_closes(&mut self) {
        if let Ok(Some(o)) = self.open_on_list() {
            self.note_open(Some(&o));
            if let Some(page) = o.page {
                self.shell.views.projects.entry(o.project.clone()).or_default().last_page = Some(page.hex());
            }
            self.picture_of_page(&o, true);
        }
    }

    /// The program ends: wait a little for the last picture.
    pub(crate) fn settle_pictures(&self) {
        if let Some(Some(p)) = &self.recents.pictures {
            p.settle(LAST);
        }
    }

    /// The picture of the project at `path`, asked for the first time it is on screen.
    pub(crate) fn thumb(&mut self, ctx: &egui::Context, path: &str) -> Option<[egui::TextureHandle; 2]> {
        if !self.recents.thumbs.contains_key(path) {
            let small = (SMALL_W * ctx.pixels_per_point()).ceil() as u32;
            let wake = self.recents.wakes.wake(ctx);
            let asked = self.pictures().map(|p| p.read(PathBuf::from(path), small, wake)).is_some();
            self.recents.thumbs.insert(path.to_string(), if asked { Thumb::Asked } else { Thumb::None });
        }
        match self.recents.thumbs.get(path) {
            Some(Thumb::Here(t)) => Some(t.clone()),
            _ => None,
        }
    }

    /// Have the file at `path` looked at, unless it was a moment ago. The open project's is not: it is held.
    pub(crate) fn look_at(&mut self, ctx: &egui::Context, path: &str) {
        ctx.request_repaint_after(LOOK_AGAIN);
        if self.recents.asked.get(path).is_some_and(|at| at.elapsed() < LOOK_AGAIN) {
            return;
        }
        self.recents.asked.insert(path.to_string(), Instant::now());
        let settings = crate::shell::host::host().settings.dir().map(std::path::Path::to_path_buf);
        // Work kept in the settings folder is known by the project alone: it is said of the newest file that has it.
        let project = self.shell.views.recent.iter().find(|r| r.is_at(path)).map(|r| r.project.clone()).unwrap_or_default();
        let newest = !project.is_empty() && self.shell.views.recent.iter().find(|r| r.project == project).is_some_and(|r| r.is_at(path));
        let project = ecad_model::hex_id(&project).filter(|_| newest).map(ProjectId);
        let ask = Ask { file: PathBuf::from(path), project, settings, copies: self.copies_folders() };
        self.recents.looks.ask(ask, self.recents.wakes.wake(ctx));
    }

    /// Have the projects that never had a file looked for, once each time Home is shown.
    pub(crate) fn look_for_unfiled(&mut self, ctx: &egui::Context) {
        if std::mem::replace(&mut self.recents.looked, true) {
            return;
        }
        if let Some(dir) = crate::shell::host::host().settings.dir() {
            self.recents.looks.find_names(dir.to_path_buf(), self.recents.wakes.wake(ctx));
            if self.shell.home.view == crate::shell::home::View::Recover {
                self.recents.looks.find_without_file(dir.to_path_buf(), self.recents.wakes.wake(ctx));
            }
        }
    }

    /// The work ECAD keeps that is not in a file, the one changed last first: of the projects on the list, as far as their files
    /// were looked at, and of those that never had a file, by name only until Recover is opened.
    pub(crate) fn left(&self) -> Vec<Left> {
        let open = self.files_open_path();
        let kept = self.shell.views.recent.iter().filter_map(|r| {
            let work = self.found_at(&r.path, open.as_deref()).work?;
            Some(Left { name: r.name.clone(), at: LeftIn::File { path: r.path.clone(), work }, worked_ms: r.worked_ms, pages: Some(r.pages) })
        });
        let read = self.recents.without_file.as_ref();
        let no_file = self.recents.unfiled.iter().filter_map(|(journal, ms)| {
            let known = read.and_then(|all| all.iter().find(|u| u.journal == *journal));
            let in_use = self.recents.in_use.contains(journal);
            if read.is_some() && known.is_none() && !in_use {
                return None;
            }
            let title = known.map(|u| u.title.as_str()).filter(|t| !t.is_empty());
            Some(Left {
                name: title.unwrap_or_else(|| crate::text::label(crate::shell::app::PROJECT_NAME)).to_string(),
                at: LeftIn::NoFile { journal: journal.clone(), in_use },
                worked_ms: known.map_or(*ms, |u| u.worked_ms),
                pages: known.map(|u| u.pages),
            })
        });
        let mut all: Vec<Left> = kept.chain(no_file).collect();
        all.sort_by_key(|l| std::cmp::Reverse(l.worked_ms));
        all
    }

    /// How many there are.
    pub(crate) fn left_count(&self) -> usize {
        self.left().len()
    }

    /// The open project's file.
    fn files_open_path(&self) -> Option<String> {
        self.recents.seen.as_ref().filter(|_| self.project_open()).map(|s| s.path.clone())
    }

    /// Have the file of every project on the list looked at, for Recover.
    pub(crate) fn look_at_all(&mut self, ctx: &egui::Context) {
        let open = self.files_open_path();
        let all: Vec<String> = self.shell.views.recent.iter().map(|r| r.path.clone()).filter(|p| open.as_ref() != Some(p)).collect();
        all.iter().for_each(|p| self.look_at(ctx, p));
    }

    /// The journal the open project keeps while it has no file: that is no work left behind.
    fn own_journal(&mut self) -> Option<PathBuf> {
        let dir = crate::shell::host::host().settings.dir()?.to_path_buf();
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| ecad_file::journal::untitled(&dir, p.id)).ok()
    }

    fn take_found(&mut self, ctx: &egui::Context, news: News) {
        self.recents.found.extend(news.files.into_iter().map(|(p, f)| (p.to_string_lossy().into_owned(), f)));
        if let Some(mut all) = news.names {
            let own = self.own_journal();
            all.retain(|(j, _)| own.as_ref() != Some(j));
            self.recents.unfiled = all;
        }
        if let Some(all) = news.without_file {
            self.recents.without_file = Some(all);
            self.recents.in_use = news.in_use;
        }
        for line in news.said {
            self.cad.session.echo(line);
        }
        self.take_pictures(ctx);
    }

    fn take_pictures(&mut self, ctx: &egui::Context) {
        let read = self.recents.pictures.iter().flatten().flat_map(Pictures::take).collect::<Vec<_>>();
        for (path, picture) in read {
            let thumb = picture.map_or(Thumb::None, |both| {
                Thumb::Here(both.map(|p| {
                    let image = ecad_widgets::rgba_image(p.px.map(|n| n as usize), &p.rgba);
                    ctx.load_texture("ecad.home.picture", image, egui::TextureOptions::LINEAR)
                }))
            });
            self.recents.thumbs.insert(path.to_string_lossy().into_owned(), thumb);
        }
    }

    /// What the last look at the file at `path` found. `open` is the open project's file, of which there is nothing to say.
    pub(crate) fn found_at(&self, path: &str, open: Option<&str>) -> Found {
        let is_open = open.is_some_and(|o| o.eq_ignore_ascii_case(path));
        self.recents.found.get(path).filter(|_| !is_open).cloned().unwrap_or_default()
    }

    /// Keep the project at `path` at the top of the list, or no more.
    pub fn set_star(&mut self, path: &str, on: bool) {
        if let Some(r) = self.shell.views.recent_at(path) {
            r.star = on;
        }
    }

    /// Take the project at `path` off the list, and delete its picture. The project is not touched.
    pub fn take_off_list(&mut self, path: &str) {
        self.shell.views.recent.retain(|r| !r.is_at(path));
        self.shell.home.selected = None;
        self.forget_picture(path);
    }

    /// Open the project at `path` in place of the open one, at its checks or its properties.
    pub(crate) fn open_at(&mut self, path: String, at: OpensAt) {
        self.open_in_place(path);
        self.recents.opens_at = (self.files.opening.is_some() || self.files.after_close.is_some()).then_some(at);
    }

    /// Show `at` of the open project.
    pub(crate) fn show_at(&mut self, at: OpensAt) {
        match at {
            OpensAt::Checks => self.show_checks(),
            OpensAt::Properties => self.open_settings(crate::settings::Section::Project),
        }
    }

    /// Look at every file on the list but the open one's, to take off those that are not there ([`App::follow_tidying`]).
    pub(crate) fn tidy_list(&mut self, ctx: &egui::Context) {
        let open = self.status().and_then(|s| s.file.path);
        let all: BTreeSet<String> =
            self.shell.views.recent.iter().filter(|r| !open.as_ref().is_some_and(|o| r.is_at(o))).map(|r| r.path.clone()).collect();
        for path in &all {
            self.recents.asked.remove(path);
            self.recents.found.remove(path);
            self.look_at(ctx, path);
        }
        self.recents.tidying = Some((Instant::now(), all));
    }

    /// Once every file has been looked at, or had its time: ask before those that are not there go off the list.
    fn follow_tidying(&mut self, ctx: &egui::Context) {
        let Some((since, all)) = &self.recents.tidying else { return };
        if since.elapsed() < ANSWERS && !all.iter().all(|p| self.recents.found.contains_key(p)) {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let gone: Vec<String> = all.iter().filter(|p| self.recents.found.get(*p).is_some_and(|f| f.gone)).cloned().collect();
        self.recents.tidying = None;
        if gone.is_empty() {
            self.dialogs.notice = Some(tr!("shell.home.nothing_to_tidy").to_string());
        } else {
            self.ask_sure(crate::shell::sure::Act::TidyList(gone));
        }
    }

    /// Call the project at `path` `name`. The open one is closed first and opened again under its new name.
    ///
    /// # Errors
    /// Why it keeps its name, in words.
    pub fn rename_project(&mut self, path: &str, name: &str) -> Result<(), AppError> {
        let file = PathBuf::from(path);
        let to = rename::renamed(&file, name).map_err(|e| rename_refused(name, &e))?;
        if to == file {
            return Ok(());
        }
        if self.status().and_then(|s| s.file.path).is_some_and(|o| o.eq_ignore_ascii_case(path)) {
            self.close_then(AfterClose::Rename { path: path.to_string(), name: name.to_string() });
            return Ok(());
        }
        self.rename_closed(path, name).map(|_| ())
    }

    /// Rename the file at `path`, which is not open here; its entry goes with it. The new path.
    fn rename_closed(&mut self, path: &str, name: &str) -> Result<String, AppError> {
        let to = rename::rename(std::path::Path::new(path), name).map_err(|e| rename_refused(name, &e))?;
        let to = to.to_string_lossy().into_owned();
        if let Some(entry) = self.shell.views.recent_at(path).cloned() {
            self.entry_is_at(entry, to.clone());
        }
        Ok(to)
    }

    /// The project at `path` was closed to be renamed: it opens again, under its old name when it could not be.
    pub(crate) fn rename_and_open(&mut self, path: String, name: &str) {
        match self.rename_closed(&path, name) {
            Ok(to) => self.open_in_place(to),
            Err(why) => {
                self.open_in_place(path);
                self.show_error(why.to_string());
            }
        }
    }

    /// Open the project that never had a file whose work is in `journal`, in place of the open one.
    pub(crate) fn open_unfiled(&mut self, journal: PathBuf) {
        // Looked at before the open project is closed for it.
        if self.take_unfiled(&journal).is_none() {
            self.recents.looked = false;
            return;
        }
        self.forget_unfiled(&journal);
        self.shell.home.open = false;
        self.close_then(AfterClose::Unfiled(journal));
    }

    /// Offer the work in `journal`, of a project that never had a file, no more. It stays in the settings folder.
    pub(crate) fn let_go_unfiled(&mut self, journal: &std::path::Path) {
        match ecad_engine::project::journal::let_go(journal) {
            Ok(_) => self.forget_unfiled(journal),
            Err(e) if e.kind() == std::io::ErrorKind::ResourceBusy => self.show_error(tr!("shell.home.unfiled_in_use").to_string()),
            Err(e) => self.show_error(e.to_string()),
        }
    }

    fn forget_unfiled(&mut self, journal: &std::path::Path) {
        self.recents.unfiled.retain(|(j, _)| j != journal);
        if let Some(all) = &mut self.recents.without_file {
            all.retain(|u| u.journal != journal);
        }
        self.recents.looked = false;
    }

    /// Offer the daily copies of the file at `path`, which is not there.
    pub(crate) fn offer_copies_of(&mut self, path: &str) {
        self.files.unread = Some(Unread { path: path.into(), why: tr!("shell.home.file_gone").to_string(), shown: false });
    }

    /// Compare the project in the file `at` with the one of the entry `path`; the entry takes the file when it is the same
    /// ([`App::take_comparison`]).
    pub fn find_at(&mut self, path: &str, at: &str) {
        let at = match self.resolve_ecad(at) {
            Ok(at) => at,
            Err(e) => return self.show_error(e.to_string()),
        };
        self.recents.comparison += 1;
        self.recents.compared = Some((path.to_string(), at.clone()));
        let asked = At { project: ProjectId(0), head: self.recents.comparison };
        self.recents.comparing.spawn(asked, move || ecad_engine::recents::looks::project_at(std::path::Path::new(&at)));
    }

    /// The file being compared with an entry's project.
    pub(crate) fn comparing(&self) -> Option<&str> {
        self.recents.compared.as_ref().map(|(_, at)| at.as_str())
    }

    fn take_comparison(&mut self, ctx: &egui::Context) {
        let Some((path, at)) = self.recents.compared.clone() else { return };
        let asked = At { project: ProjectId(0), head: self.recents.comparison };
        let Some(done) = self.recents.comparing.take(asked).pop() else {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        };
        self.recents.compared = None;
        let Some(entry) = self.shell.views.recent_at(&path).cloned() else { return };
        let file = crate::shell::status_bar::name_of(&at);
        match done {
            Ok(Ok(id)) if id.hex() == entry.project => self.entry_is_at(entry, at),
            // An entry with no ID has not been open here since ECAD notes them.
            Ok(Ok(_)) if entry.project.is_empty() => self.show_error(tr!("shell.home.project_not_known", name = entry.name)),
            Ok(Ok(_)) => self.show_error(tr!("shell.home.another_project", file = file, name = entry.name)),
            Ok(Err(e)) => self.show_error(e.to_string()),
            Err(e) => self.show_error(e.to_string()),
        }
    }

    /// The project of `entry` is in the file `at`.
    fn entry_is_at(&mut self, entry: Recent, at: String) {
        let there = self.shell.views.recent_at(&at).cloned().filter(|_| !entry.is_at(&at));
        match &there {
            // It is on the list from there too: that one's picture is as new.
            Some(_) => self.take_off_list(&entry.path),
            None => {
                self.shell.views.recent.retain(|r| !r.is_at(&entry.path));
                self.recents.thumbs.remove(&entry.path);
                self.recents.found.remove(&entry.path);
                if let Some(p) = self.pictures() {
                    p.moved(PathBuf::from(&entry.path), PathBuf::from(&at));
                }
            }
        }
        let worked_ms = there.as_ref().map_or(0, |t| t.worked_ms).max(entry.worked_ms);
        let star = entry.star || there.as_ref().is_some_and(|t| t.star);
        let name = crate::shell::status_bar::name_of(&at);
        let _ = self.shell.views.note_recent(Recent { name, path: at.clone(), worked_ms, star, ..there.unwrap_or(entry) });
        self.shell.home.selected = Some(at);
    }

    /// Wait until the looks, the pictures and a comparison asked for are done, at most `most` (tests; the window never
    /// waits). Whether they are.
    pub fn settle_recents(&mut self, ctx: &egui::Context, most: Duration) -> bool {
        let end = Instant::now() + most;
        let left = || end.saturating_duration_since(Instant::now());
        let compared = self.recents.comparing.wait(left());
        let drawn = self.recents.pictures.iter().flatten().all(|p| p.settle(left()));
        let news = self.recents.looks.settle(left());
        self.take_found(ctx, news);
        self.take_comparison(ctx);
        compared && drawn && !left().is_zero()
    }
}
