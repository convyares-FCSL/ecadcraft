//! The app's project files: new, open, save, save as, the file dialog's state, conversion of old
//! files, snapshots, and closing (the held close, quitting).

use crate::AppError;
use crate::shell::app::*;
use crate::shell::copies::Unread;
use crate::shell::file_versions::why_not_open;
use ecad_canvas::view::closing::{Choice, Closing};
use ecad_engine::history::event_log::EventKind;
use ecad_engine::project::journal::NotGiven;
use ecad_engine::project::save_as::{NEW_FILE, NewFile};
use ecad_engine::{Persistence, Project, ProjectFileError, ProjectHandle, session_seed};
use ecad_file::binding::ENDING;
use ecad_text_macros::tr;
use serde_json::json;
use std::path::PathBuf;

/// The longest a close waits for the file without a word.
const UNNOTICED: std::time::Duration = std::time::Duration::from_millis(100);

/// Why the app did not open a project file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OpenProjectError {
    /// A project is open already: close it first.
    #[error("an ECAD project is already open; close it first")]
    AlreadyOpen,
    /// The file did not open; the variant says what the person can do.
    #[error(transparent)]
    File(#[from] ProjectFileError),
}

impl App {
    /// Open the work of a project that had no file yet, kept in `journal`, and give it a file in the default folder. When it
    /// cannot be opened, Home says why.
    pub(crate) fn open_untitled(&mut self, journal: &std::path::Path) {
        let settings = crate::shell::host::host().settings.clone();
        let Some(found) = self.take_unfiled(journal) else {
            self.shell.home.open = true;
            return;
        };
        let name = crate::text::label(PROJECT_NAME);
        let (p, mut line) = match Project::open_untitled(&mut self.cad.session, name, found, session_seed(), settings) {
            Ok(v) => v,
            Err(e) => return self.show_error(e.to_string()),
        };
        self.attach(p);
        match self.make_file("", name) {
            Ok(()) => {
                let path = self.status().and_then(|s| s.file.path).unwrap_or_default();
                line = tr!("shell.files.line_its_file_is_path", line = line, path = path);
            }
            Err(e) => line = format!("{line} {e}"),
        }
        self.cad.session.echo(line.clone());
        self.dialogs.notice = Some(line);
    }

    /// The work in `journal` for this session; when it is not to be had, that is said.
    pub(crate) fn take_unfiled(&mut self, journal: &std::path::Path) -> Option<ecad_engine::project::journal::Untitled> {
        match ecad_engine::project::journal::untitled_journal(journal) {
            Ok(found) => return Some(found),
            Err(NotGiven::InUse) => self.show_error(tr!("shell.home.unfiled_in_use").to_string()),
            Err(NotGiven::NoWork(said)) => {
                let none = tr!("shell.home.unfiled_no_work").to_string();
                self.show_error(said.map_or(none.clone(), |s| format!("{none} {s}")));
            }
        }
        None
    }

    /// Give the project a file named `name` in `folder` (the default folder when empty): `name 2`, `name 3` … when the
    /// name is taken, so no file is ever replaced.
    fn make_file(&mut self, folder: &str, name: &str) -> Result<(), AppError> {
        let file = self.new_file(folder, name)?;
        let p = self.project.clone().ok_or_else(|| AppError::refused("no ECAD project is open"))?;
        let made = p.make_file(&mut self.cad.session, &file);
        self.after_logic();
        made.map_err(AppError::from)
    }

    /// The file of a new project: `name` in `folder`, the default folder when that is empty.
    fn new_file(&self, folder: &str, name: &str) -> Result<NewFile, AppError> {
        let folder = match folder.trim() {
            "" => self.in_default_folder(""),
            f => f.to_string(),
        };
        let folder = folder.trim_end_matches(['/', '\\']);
        let path = self.resolve_ecad(&format!("{folder}{}{name}.{ENDING}", std::path::MAIN_SEPARATOR))?;
        // Without a known home the default folder cannot be made; making the file then reports what it finds.
        let own_folder = self.resolve(&crate::shell::host::host().default_folder).ok();
        Ok(NewFile { path, own_folder })
    }

    /// Whether New project's dialog was answered as it stood: nobody gave or chose anything.
    fn as_offered(&self, asked: &NewProject) -> bool {
        let own = asked.standard.is_none() && asked.template.is_none() && asked.facts.is_blank() && asked.language.is_none();
        own && asked.name == crate::text::label(PROJECT_NAME) && asked.folder == self.in_default_folder("").trim()
    }

    /// Create a new project (only when none is open), and its file in the folder New project's dialog named. One that starts from
    /// another project is made beside the window ([`crate::shell::making`]). Of a dialog nobody
    /// changed anything in, the file is made at the project's first change. With no dialog before it, it has no file: its changes are
    /// kept in the settings folder until Save As.
    ///
    /// # Errors
    /// A project is already open, or creating it failed.
    pub fn new_project(&mut self) -> Result<(), AppError> {
        if self.project_open() || self.files.making.is_some() {
            return Err(AppError::refused("an ECAD project is already open; close it first"));
        }
        let asked = self.files.pending_new.take();
        let name = asked.as_ref().map(|a| a.name.trim()).filter(|n| !n.is_empty()).unwrap_or(crate::text::label(PROJECT_NAME)).to_string();
        let p = match asked.as_ref().and_then(|a| a.template.as_deref()) {
            Some(from) => {
                let from = self.resolve_ecad(from)?;
                if let Some(asked) = asked.clone().filter(|_| !self.builds_inline) {
                    self.start_making(from, name, asked);
                    return Ok(());
                }
                let settings = crate::shell::host::host().settings.clone();
                ecad_engine::template::start_from(&mut self.cad.session, &from, &name, session_seed(), &settings)?
            }
            None => Project::create_with(&mut self.cad.session, &name, session_seed(), Persistence::File)?,
        };
        self.show_new(p, &name, asked)
    }

    /// Show the project `p` just made, called `name`, with what New project's dialog `asked` for, and give it its file.
    ///
    /// # Errors
    /// The project could not be reached.
    pub(crate) fn show_new(&mut self, p: ProjectHandle, name: &str, asked: Option<NewProject>) -> Result<(), AppError> {
        let settings = crate::shell::host::host().settings.clone();
        p.configure(&mut self.cad.session, |p| p.display.view_settings = settings)?;
        self.attach(p.clone());
        for line in INTRO {
            self.cad.session.echo(*line);
        }
        let as_offered = asked.as_ref().is_some_and(|a| self.as_offered(a));
        let beside = !self.builds_inline && asked.as_ref().is_some_and(|a| a.template.is_some());
        // New project's dialog chose another project's standard: it is copied first (one transaction).
        let (folder, from, facts, language) = asked.map(|a| (Some(a.folder), a.standard, a.facts, a.language)).unwrap_or_default();
        if let Some(from) = from {
            let params = ecad_electrical::styles::commands::styles::StandardParams { from: Some(from), ..Default::default() };
            if let Some(e) = self.run_typed::<ecad_electrical::styles::commands::styles::Standard>(&params) {
                self.show_error(e);
            }
        }
        if let Some(e) = self.set_new_facts(facts, language) {
            self.show_error(e);
        }
        // Its file is made at once, or by its first change, so nothing is ever left to save.
        let made = match folder {
            Some(folder) if as_offered => self
                .new_file(&folder, name)
                .and_then(|file| p.configure(&mut self.cad.session, |p| p.file_at_first_change(file)).map_err(AppError::from)),
            Some(folder) if beside => self
                .new_file(&folder, name)
                .and_then(|file| p.start_file(&mut self.cad.session, &file).map_err(AppError::from))
                .inspect(|()| self.files.copying = true),
            Some(folder) => self.make_file(&folder, name),
            None => Ok(()),
        };
        if let Err(e) = made {
            self.show_error(e.to_string());
        }
        Ok(())
    }

    /// Give the project just made what New project's dialog was told: its details, the language of its drawings and who draws its
    /// first revision, each a step of its own. Why one was refused; the others are set all the same.
    fn set_new_facts(&mut self, facts: crate::shell::home::NewFacts, language: Option<ecad_model::Language>) -> Option<String> {
        use ecad_electrical::commands::input::TextOrNumber;
        use ecad_electrical::language::{LANGUAGE, Prints as _};
        use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams, Revision, RevisionParams};
        use ecad_electrical::styles::commands::defaults::{Setdefault, SetdefaultParams};
        let given = |t: String| Some(t.trim().to_string()).filter(|t| !t.is_empty()).map(Some);
        let details = ProjectpropsParams {
            project_number: given(facts.project_number),
            customer: given(facts.customer),
            site: given(facts.site),
            company: given(facts.company),
            drawing_number: given(facts.drawing_number),
            ..Default::default()
        };
        let mut refused = Vec::new();
        if !details.is_empty() {
            refused.extend(self.run_typed::<Projectprops>(&details));
        }
        if let Some(l) = language.filter(|l| self.read_doc(ecad_model::Language::of) != Some(*l)) {
            let value = Some(TextOrNumber::Text(ecad_model::Word::word(l).to_string()));
            refused.extend(self.run_typed::<Setdefault>(&SetdefaultParams { key: LANGUAGE.key.to_string(), value, ..Default::default() }));
        }
        if let Some(drawn) = given(facts.drawn) {
            refused.extend(self.run_typed::<Revision>(&RevisionParams { drawn: Some(drawn), ..Default::default() }));
        }
        (!refused.is_empty()).then(|| refused.join(" "))
    }

    /// Open the project file at `path` (only when no project is open). Returns what opening
    /// found, in words; anything beyond a clean open is also shown in a dialog.
    ///
    /// # Errors
    /// [`OpenProjectError::AlreadyOpen`], or the file's [`ProjectFileError`].
    pub fn open_project(&mut self, path: &str) -> Result<String, OpenProjectError> {
        if self.project_open() {
            return Err(OpenProjectError::AlreadyOpen);
        }
        let path = self.resolve_ecad(path).map_err(ProjectFileError::from)?;
        let settings = crate::shell::host::host().settings.clone();
        let opened = ProjectHandle::open_file_in(&mut self.cad.session, &path, session_seed(), settings).inspect_err(|e| self.not_read(&path, e))?;
        Ok(self.opened(opened))
    }

    /// The file at `path` could not be opened: when there is nothing to read in it, its copies are looked for.
    fn not_read(&mut self, path: &str, e: &ProjectFileError) {
        use ProjectFileError as E;
        if !self.files.opening_sample && matches!(e, E::NotFound(_) | E::NotAProject(_) | E::Damaged(_) | E::Io(_) | E::Other(_)) {
            self.files.unread = Some(Unread { path: path.into(), why: e.to_string(), shown: false });
        }
    }

    /// Open the project file at `path` on the background pool: the file is read and checked there while the window
    /// says "Opening…" ([`crate::shell::app::Files::opening`]), and the project is shown on a later frame
    /// ([`App::take_opened`]). A failure is shown in a dialog. Open, Home's recent list and its sample open this way.
    pub fn open_project_in_background(&mut self, path: &str) {
        self.read_in_background(path, false);
    }

    /// Open the sample at `path` to look round in ([`ecad_engine::samples::open`]), as [`App::open_project_in_background`]
    /// opens a project.
    pub(crate) fn open_sample_in_background(&mut self, path: &str) {
        self.read_in_background(path, true);
    }

    fn read_in_background(&mut self, path: &str, sample: bool) {
        if self.project_open() || self.files.opening.is_some() || self.files.making.is_some() {
            self.dialogs.notice = Some(OpenProjectError::AlreadyOpen.to_string());
            return;
        }
        let path = match self.resolve_ecad(path) {
            Ok(p) => p,
            Err(e) => {
                self.show_error(OpenProjectError::from(ProjectFileError::from(e)).to_string());
                return;
            }
        };
        let settings = crate::shell::host::host().settings.clone();
        let seed = session_seed();
        self.files.open_serial += 1;
        self.files.opening = Some(path.clone());
        self.files.opening_sample = sample;
        let at = ecad_engine::background::At { project: ecad_model::ProjectId(0), head: self.files.open_serial };
        self.files.open_job.spawn(
            at,
            move || {
                if sample { ecad_engine::samples::open(&path, seed) } else { ProjectHandle::read_file(&path, seed, settings) }
            },
        );
    }

    /// Show the project read on the background pool once it is ready. Called every frame.
    pub fn take_opened(&mut self) {
        if self.files.opening.is_none() {
            return;
        }
        let at = ecad_engine::background::At { project: ecad_model::ProjectId(0), head: self.files.open_serial };
        let Some(done) = self.files.open_job.take(at).pop() else { return };
        let path = self.files.opening.take().unwrap_or_default();
        let opened = match done {
            Ok(read) => read.and_then(|o| o.attach(&mut self.cad.session)).inspect_err(|e| self.not_read(&path, e)).map_err(OpenProjectError::from),
            Err(e) => Err(OpenProjectError::from(ProjectFileError::Other(e.to_string()))),
        };
        match opened {
            Ok(o) => {
                self.opened(o);
            }
            Err(e) => {
                self.recents.opens_at = None;
                self.show_error(why_not_open(&e, &path));
            }
        }
    }

    /// Wait for a project being read on the background pool, at most `timeout`, and show it (tests and headless
    /// runs; the window never waits). Whether it is open now.
    pub fn wait_opened(&mut self, timeout: std::time::Duration) -> bool {
        self.files.open_job.wait(timeout);
        self.take_opened();
        self.project_open()
    }

    /// Attach a project just opened: echo what opening found, and say what else there is: in passing when it asks nothing of the
    /// person, otherwise in a notice. Returns the summary.
    fn opened(&mut self, (p, mut summary): (ProjectHandle, String)) -> String {
        self.attach(p);
        let updated = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.storage.updated.clone()).ok().flatten());
        if let Some(u) = updated {
            summary = summary.replace(&u.sentence(), &crate::shell::file_versions::brought_up_to_date(&u));
        }
        for line in summary.lines() {
            self.cad.session.echo(line.to_string());
        }
        let sample = self.status().is_some_and(|s| s.sample);
        self.files.copy_due = !sample;
        if !sample {
            self.show_last_page();
        }
        let damage = self.project.clone().and_then(|p| {
            p.read(&mut self.cad.session, |p, _| p.storage.open_report.as_ref().is_some_and(|r| r.damage.is_some()).then(|| p.path.clone()).flatten())
                .ok()
                .flatten()
        });
        self.files.unread = damage.map(|path| Unread { path: path.into(), why: tr!("shell.copies.part_is_shown").to_string(), shown: true });
        let plain = self.project.clone().is_some_and(|p| p.read(&mut self.cad.session, |p, _| p.storage.open_plain).unwrap_or(false));
        if plain {
            self.say_in_passing(summary.lines().skip(1).collect::<Vec<_>>().join(" "));
        } else {
            self.dialogs.notice = Some(summary.clone());
        }
        if let Some(at) = self.recents.opens_at.take() {
            self.show_at(at);
        }
        summary
    }

    /// Show the page the project just opened was left on, if it still has it.
    fn show_last_page(&mut self) {
        let Some(key) = self.project_key() else { return };
        let last = self.shell.views.projects.get(&key).and_then(|v| v.last_page.as_deref()).and_then(ecad_model::hex_id).map(ecad_model::PageId);
        let first = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.active_page()).ok()).flatten();
        if let Some(page) = last.filter(|l| Some(*l) != first && self.read_doc(|doc| doc.pages().contains_key(l)).unwrap_or(false)) {
            let _ = self.show_page(page);
        }
    }

    /// The folder for the 3D link where a person chose none: in the home folder, `None` when that is not known.
    pub(crate) fn own_link_folder(&self) -> Option<ecad_engine::underlay::exchange_folder::Folder> {
        self.files.home.as_deref().map(ecad_engine::underlay::exchange_folder::Folder::in_home)
    }

    /// Take the folder for the 3D link from this computer's settings: the one a person chose, else the one in the home folder.
    pub fn use_link_folder(&mut self) {
        use ecad_engine::underlay::exchange_folder::Folder;
        let chosen = Some(self.shell.state.link_folder.trim()).filter(|f| !f.is_empty()).and_then(|f| self.resolve(f).ok());
        self.set_exchange_folder(chosen.map(Folder::at).or_else(|| self.own_link_folder()));
    }

    /// Take `folder` as this machine's folder for the 3D link, for the project open now and those opened later.
    pub fn set_exchange_folder(&mut self, folder: Option<ecad_engine::underlay::exchange_folder::Folder>) {
        self.files.exchange = folder;
        self.give_what_is_here();
    }

    /// The open project's commands find a panel's drawing in the folder for the 3D link, and the libraries of this computer, a person's
    /// and an agent's alike.
    fn give_what_is_here(&mut self) {
        let folder = self.files.exchange.clone();
        let libraries = self.library.libraries.shelf.clone();
        if let Some(p) = &self.project {
            let _ = p.configure(&mut self.cad.session, |p| {
                p.storage.exchange_folder = folder;
                p.display.libraries = libraries;
            });
        }
    }

    fn attach(&mut self, p: ProjectHandle) {
        self.project = Some(p);
        self.give_what_is_here();
        self.seen.project_serial += 1;
        self.branch.seen = None;
        self.shell.undoing = crate::shell::undoing::Undoing::default();
        self.note_steps();
        self.files.keep_open = None;
        self.panel.clear();
        // A symbol that was being drawn is the project's before, and stands among the drafts of that one.
        self.library.builder = None;
        self.library.back_to_page = false;
        // What the project before was told of is not this one's.
        self.say_in_passing(String::new());
        self.dialogs.preview = None;
        // Output files and folders belong to the project: Publish starts again from its defaults.
        self.dialogs.print_book = None;
        self.dialogs.print = None;
        self.shell.labels = None;
        self.dialogs.excel = None;
        self.publish.dxf_folder.clear();
        self.publish.note = None;
        self.sync_keep_open();
        self.debugger.reset();
        self.seen.events = self.event_count();
        // A project always opens on Draw, never under Home (the Home button shows it).
        self.shell.home.open = false;
        self.shell.home.selected = None;
        self.shell.state.set_workspace(crate::shell::Workspace::Draw);
        self.shell.forget_pages();
        self.shell.settings_open = false;
        // Thick and thin cable lines only show with lineweights on, unless the
        // user has chosen Show/Hide Lineweight since the app started.
        let shown = &mut self.cad.session.settings.lwdisplay;
        if self.seen.lwdisplay_set.is_none_or(|set| *shown == set) {
            *shown = true;
            self.seen.lwdisplay_set = Some(true);
        }
        // Symbols snap to the 5 mm terminal grid of ECAD pages;
        // F9 turns it off.
        self.cad.session.settings.snapmode = true;
    }

    /// Ctrl+S: say how the project's work is kept, in the bottom bar. It writes nothing; the file is written by itself.
    pub fn say_saving(&mut self, ctx: &eframe::egui::Context) {
        if self.project_open() {
            crate::shell::status_bar::say(ctx, &self.save_state().sentence());
        }
    }

    /// Put everything in the file now: before a close, which then has nothing to ask. Nothing in the window offers it.
    ///
    /// # Errors
    /// No project is open, or its file could not be written; the changes stay in the journal, and it is said.
    pub fn write_rest(&mut self) -> Result<(), AppError> {
        let p = self.project.clone().filter(|_| self.project_open()).ok_or(AppError::refused("no ECAD project is open"))?;
        let r = p.write_rest(&mut self.cad.session);
        self.report_saves();
        r.map_err(AppError::from)
    }

    /// [`App::write_rest`] at the end of a close: a file that could not be written a moment ago is not tried again.
    pub(crate) fn write_last(&mut self) -> Result<(), AppError> {
        let p = self.project.clone().filter(|_| self.project_open()).ok_or(AppError::refused("no ECAD project is open"))?;
        let r = p.write_last(&mut self.cad.session);
        self.report_saves();
        r.map_err(AppError::from)
    }

    /// Put what is left in the file before `how`, without holding the window up. Whether that takes longer than a person
    /// notices: then the window says that it is saving, and [`App::go_on_leaving`] goes on with `how` once it is done.
    pub(crate) fn leave(&mut self, how: Leaving) -> bool {
        match self.files.leaving {
            Some(Leaving::Ready) => {
                self.files.leaving = None;
                return false;
            }
            // Asked again meanwhile: the window goes with the project, not the other way round.
            Some(now) => {
                self.files.leaving = Some(if how == Leaving::Window { how } else { now });
                return true;
            }
            None => {}
        }
        let Some(p) = self.project.clone().filter(|_| self.project_open()) else { return false };
        p.start_rest(&mut self.cad.session);
        let waits = p.still_writing(&mut self.cad.session, UNNOTICED);
        if !self.follow_copy() {
            return true;
        }
        self.report_saves();
        self.files.leaving = waits.then_some(how);
        waits
    }

    /// Go on with a close or quit that waited for the file, once it has everything or cannot be written. Called every
    /// frame.
    pub(crate) fn go_on_leaving(&mut self, ctx: &eframe::egui::Context) {
        let Some(how) = self.files.leaving.filter(|l| *l != Leaving::Ready) else { return };
        if let Some(p) = self.project.clone().filter(|_| self.project_open())
            && p.still_writing(&mut self.cad.session, std::time::Duration::ZERO)
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(20));
            return;
        }
        ctx.request_repaint();
        if !self.follow_copy() {
            return;
        }
        if how == Leaving::Window {
            self.files.leaving = Some(Leaving::Ready);
            self.cad.quit_requested = true;
        } else {
            self.files.leaving = None;
            self.close_project();
            self.follow_close();
        }
    }

    /// Close the project, as File ▸ Close does: at once when what is left is quickly in the file, otherwise as soon as it
    /// is, and the window says so meanwhile.
    pub fn ask_to_close(&mut self) {
        if !self.leave(Leaving::Project) {
            self.close_project();
        }
    }

    /// Write the project's file when it is due. Called every frame; asks for the next frame by the time it is due again.
    pub(crate) fn autosave(&mut self, ctx: &eframe::egui::Context) {
        if let Some(p) = self.project.clone()
            && let Some(again) = p.autosave(&mut self.cad.session, std::time::Instant::now())
        {
            ctx.request_repaint_after(again);
        }
    }

    /// Save the project as `path` (a `.ecadproj` file; the extension is added when missing; `~` is
    /// the home folder ([`App::files`])). ECAD's own folder for new projects is
    /// created if it does not exist yet; no other folder is.
    ///
    /// # Errors
    /// No project is open, the path is refused, or the save failed (also shown in a dialog).
    pub fn save_as(&mut self, path: &str) -> Result<(), AppError> {
        self.save_as_checked(path, true).map_err(AppError::from)
    }

    /// [`App::save_as`] that refuses to replace another file unless `replace` is set, in the
    /// same call as the save.
    ///
    /// # Errors
    /// As [`App::save_as`]; [`ecad_engine::file::SaveAsRefused::Exists`] when another file is there.
    pub(crate) fn save_as_checked(&mut self, path: &str, replace: bool) -> Result<(), ecad_engine::file::SaveAsError> {
        let (target, own) = self.save_as_target(path)?;
        let r = ecad_engine::save_project_as(&mut self.cad.session, std::path::Path::new(&target), own.as_deref(), replace);
        match &r {
            Ok(v) => {
                if let Some(m) = v.get("message").and_then(serde_json::Value::as_str) {
                    for l in m.lines() {
                        self.cad.session.echo(l.to_string());
                    }
                }
            }
            Err(e) => self.cad.session.echo(e.to_string()),
        }
        self.after_logic();
        r.map(|_| ())
    }

    /// The file a Save As `path` makes, its folder made if it is ECAD's own, and the project's file now.
    fn save_as_target(&mut self, path: &str) -> Result<(String, Option<PathBuf>), ecad_engine::file::SaveAsError> {
        use ecad_engine::file::SaveAsError;
        self.focus_project().map_err(|e| SaveAsError::Failed(e.to_string()))?;
        let target = self.resolve_ecad(path).map_err(|e| SaveAsError::Failed(e.to_string()))?;
        // Without a known home the default folder cannot be made; the save goes on and reports what it finds.
        if let Ok(default) = self.resolve(&crate::shell::host::host().default_folder) {
            ecad_engine::ensure_default_folder(std::path::Path::new(&target), &default).map_err(|e| SaveAsError::Failed(format!("{target}: {e}")))?;
        }
        Ok((target, self.status().and_then(|s| s.file.path).map(PathBuf::from)))
    }

    /// Start [`App::save_as_checked`] and go on working while the new file is made; [`App::follow_copy`] says how it
    /// ended. A run without a window has no frames to follow it, and waits.
    ///
    /// # Errors
    /// As [`App::save_as_checked`], for what is known before anything is written.
    pub(crate) fn start_save_as(&mut self, path: &str, replace: bool) -> Result<(), ecad_engine::file::SaveAsError> {
        use ecad_engine::file::SaveAsError;
        if self.builds_inline {
            return self.save_as_checked(path, replace);
        }
        let (target, own) = self.save_as_target(path)?;
        if !replace {
            ecad_engine::file::replaces_nothing(std::path::Path::new(&target), own.as_deref())?;
        }
        let p = self.project.clone().ok_or_else(|| SaveAsError::Failed("no ECAD project is open".into()))?;
        p.start_save_as(&mut self.cad.session, &target).map_err(|e| SaveAsError::Failed(e.to_string()))?;
        self.files.copying = true;
        Ok(())
    }

    /// The new file is being made, or is there: `closing`, a close that asked for it, goes on once it is there.
    pub(crate) fn once_copied(&mut self, closing: Option<Closing>) {
        let Some(closing) = closing else { return };
        if self.files.copying {
            self.files.after_copy = Some(AfterCopy::Close(closing));
            return;
        }
        // Saved: let the page view carry on closing (its Save finds nothing left to write).
        self.cad.closing = Some(closing);
        self.cad.answer_close(Choice::Save);
        self.after_logic();
    }

    /// Take the outcome of the Save As under way once it has ended, and go on with what waited for it. One that failed
    /// is said in a dialog, and nothing closes. Whether nothing failed. Called every frame.
    pub(crate) fn follow_copy(&mut self) -> bool {
        if !self.files.copying {
            return true;
        }
        let Some(p) = self.project.clone().filter(|_| self.project_open()) else {
            (self.files.copying, self.files.after_copy) = (false, None);
            return true;
        };
        let ended = p.take_save_as(&mut self.cad.session);
        if ended.is_none() && p.still_copying(&mut self.cad.session, std::time::Duration::ZERO) {
            return true;
        }
        self.report_saves();
        self.files.copying = false;
        let after = self.files.after_copy.take();
        let failed = ended.and_then(Result::err);
        if let Some(e) = &failed {
            let words = match e {
                // The new file is there and the project in it: only the disk did not confirm it.
                ProjectFileError::Unconfirmed(_) => e.to_string(),
                _ => {
                    let name = self.status().map(|s| s.name).unwrap_or_default();
                    tr!("shell.files.name_was_not_saved_as", name = name, e = e.to_string())
                }
            };
            self.show_error(words);
            let closing = self.files.leaving.take().is_some() || !matches!(after, None | Some(AfterCopy::SaveAs(None)));
            if closing {
                self.files.after_close = None;
                self.cad.session.echo(tr!("shell.files.close_cancelled_the_ecad_project_stays"));
            }
        }
        match after {
            Some(AfterCopy::Close(closing)) if failed.is_none() => self.once_copied(Some(closing)),
            Some(AfterCopy::SaveAs(closing)) if failed.is_none() => self.save_as_with(closing),
            _ => {}
        }
        self.sync_keep_open();
        failed.is_none()
    }

    /// Make a page of the project the active document (Save and Save As act on it).
    fn focus_project(&mut self) -> Result<(), AppError> {
        let owned = |t: &Self, uid: u64| t.cad.session.ext.owner_of(uid).is_some();
        if self.cad.session.state().is_ok_and(|st| owned(self, st.uid)) {
            return Ok(());
        }
        if let Some(i) = self.cad.session.docs.iter().position(|d| owned(self, d.uid)) {
            return (self.cad.run("document.switch", json!({ "index": i })).map(|_| ())).map_err(AppError::from);
        }
        // The page window was closed: show the page again first.
        self.show_page_window().map(|_| ())
    }

    /// Open the page window again, on the page shown last (else the first page). Returns its uid.
    fn show_page_window(&mut self) -> Result<u64, AppError> {
        let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
        let page = p
            .read(&mut self.cad.session, |p, _| p.active_page().or(self.panel.active).or_else(|| p.ledger.document().page_order().first().copied()))?
            .ok_or(AppError::refused("the project has no pages"))?;
        p.open_page(&mut self.cad.session, page).map_err(AppError::from)
    }

    /// Title of the project close waiting for an answer.
    pub fn pending_close(&self) -> Option<&str> {
        self.files.held.as_ref().map(|h| h.title.as_str())
    }

    /// The open file dialog: its kind and the path typed so far.
    pub fn dialog(&self) -> Option<(DialogKind, &str, Option<&str>)> {
        self.files.dialog.as_ref().map(|d| (d.kind, d.path.as_str(), d.error.as_deref()))
    }

    /// Save As: the system's Save dialog where there is one ([`crate::shell::pick`]), else the app's path dialog,
    /// suggesting the current file or a name in the default folder.
    pub fn request_save_as(&mut self) {
        self.save_as_with(None);
    }

    /// Save As, with the close that waits for it (if any). While another is under way it is asked for once that has ended.
    pub(crate) fn save_as_with(&mut self, closing: Option<Closing>) {
        // The copy of a sample is a project of its own.
        if self.status().is_some_and(|s| s.sample) {
            self.use_open_sample();
            return;
        }
        if self.files.copying {
            self.files.after_copy = Some(AfterCopy::SaveAs(closing));
            return;
        }
        if self.can_pick() {
            self.files.pick_close = closing;
            self.choose_file(crate::shell::pick::PickFor::SaveAs);
        } else {
            self.show_path_dialog(DialogKind::SaveAs, closing);
        }
    }

    /// Whether a Save As that a close waits for is being asked (the path dialog or the system's) or made.
    pub(crate) fn save_as_for_close(&self) -> bool {
        self.files.dialog.as_ref().is_some_and(|d| d.then_close.is_some())
            || self.files.pick_close.is_some()
            || !matches!(self.files.after_copy, None | Some(AfterCopy::SaveAs(None)))
    }

    /// Open from the menus and Home: the system's Open dialog first, and the current project closes only once a
    /// file is chosen; without one, the current project closes and the app's path dialog asks.
    pub fn open_project_dialog(&mut self) {
        self.choose_file(crate::shell::pick::PickFor::OpenProject);
    }

    /// New or Open from the menus: an open project is closed first, as **Close** does, and `then` follows once it has closed; cancelling a close
    /// that asks keeps the project and drops `then`.
    pub fn close_then(&mut self, then: AfterClose) {
        if !self.project_open() {
            self.files.after_close = None;
            self.after_close(then);
            return;
        }
        self.files.after_close = Some(then);
        self.ask_to_close();
        self.follow_close();
    }

    /// Carry out [`App::close_then`]'s step once the project has closed, or drop it when the
    /// close ended with the project still open (cancelled, or a save that failed and was left).
    pub(crate) fn follow_close(&mut self) {
        let Some(then) = self.files.after_close.clone() else { return };
        if !self.project_open() {
            self.files.after_close = None;
            self.after_close(then);
            return;
        }
        let asking = self.files.leaving.is_some()
            || self.files.held.is_some()
            || self.save_as_for_close()
            || self.files.confirming_close
            || self.cad.closing.is_some();
        if !asking {
            self.files.after_close = None;
            self.files.pending_new = None;
            self.shell.home.asked = None;
            self.files.pending_open = None;
            self.recents.opens_at = None;
        }
    }

    fn after_close(&mut self, then: AfterClose) {
        match then {
            AfterClose::New => {
                if let Err(e) = self.new_project() {
                    self.not_made(&e);
                } else if self.files.making.is_none() {
                    self.shell.home.asked = None;
                }
            }
            AfterClose::Open => match self.files.pending_open.take() {
                // The file is known (the system's Open dialog, Home's recent list or sample): it is read on the
                // background pool.
                Some(path) => self.open_project_in_background(&path),
                None => self.request_open(),
            },
            AfterClose::Sample => {
                if let Some(path) = self.files.pending_open.take() {
                    self.open_sample_in_background(&path);
                }
            }
            AfterClose::Unfiled(journal) => {
                self.open_untitled(&journal);
            }
            AfterClose::Rename { path, name } => self.rename_and_open(path, &name),
        }
    }

    /// Open the Open dialog.
    pub fn request_open(&mut self) {
        self.show_path_dialog(DialogKind::Open, None);
    }

    /// The app's own path dialog, for Open or Save As where the system's pickers are not available.
    pub(crate) fn show_path_dialog(&mut self, kind: DialogKind, then_close: Option<Closing>) {
        let suggested = match (kind, self.status()) {
            (DialogKind::SaveAs, Some(s)) => s.file.path.unwrap_or_else(|| self.in_default_folder(&format!("{}.{ENDING}", s.name.to_lowercase()))),
            (DialogKind::SaveOwnSettings, _) => self.in_default_folder(crate::settings::carry::FILE_NAME),
            _ => self.in_default_folder(""),
        };
        self.files.dialog =
            Some(FileDialog { kind, path: suggested, error: None, then_close, confirmed_replace: None, focused: false, listed: None });
    }

    /// Ask with the app's own path dialog where the project on Home's list with the path `path` is now.
    pub(crate) fn find_typed(&mut self, path: String) {
        self.recents.looking_for = Some(path);
        self.show_path_dialog(DialogKind::FindProject, None);
    }

    /// The folder of the Open dialog, or Find the file's (the typed path's, or the path itself when it ends in a
    /// separator) and the `.ecadproj` files in it; `None` for the other dialogs or a path that does not resolve.
    pub fn dialog_projects(&mut self) -> Option<(PathBuf, Vec<String>)> {
        let typed = self.files.dialog.as_ref().filter(|d| matches!(d.kind, DialogKind::Open | DialogKind::FindProject))?.path.trim().to_string();
        let resolved = self.resolve(&typed).ok()?;
        let folder = if typed.is_empty() || typed.ends_with(['/', '\\']) { resolved } else { resolved.parent()?.to_path_buf() };
        let list = self.files.list_projects;
        let d = self.files.dialog.as_mut()?;
        if d.listed.as_ref().is_none_or(|(f, _)| *f != folder) {
            d.listed = Some((folder.clone(), list(&folder)));
        }
        d.listed.clone()
    }

    /// Take the project file `name` from the dialog's list.
    pub fn pick_project(&mut self, name: &str) {
        let Some((folder, names)) = self.dialog_projects() else { return };
        if !names.iter().any(|n| n == name) {
            return;
        }
        self.set_dialog_path(&folder.join(name).to_string_lossy());
        self.confirm_dialog();
    }

    /// Type a path into the open file dialog.
    pub fn set_dialog_path(&mut self, path: &str) {
        if let Some(d) = &mut self.files.dialog {
            d.path = path.to_string();
        }
    }

    /// Cancel the open file dialog (a close waiting for it is cancelled too).
    pub fn cancel_dialog(&mut self) {
        if self.files.dialog.take().is_some_and(|d| d.then_close.is_some()) {
            self.cad.session.echo(tr!("shell.files.close_cancelled_the_ecad_project_stays"));
        }
        self.sync_keep_open();
    }

    /// Confirm the open file dialog: open, or save as, the path typed. On failure the dialog
    /// stays open with the reason. Saving over an existing file other than the project's own asks
    /// once more first.
    pub fn confirm_dialog(&mut self) {
        let Some(mut d) = self.files.dialog.take() else { return };
        self.files.confirming_close = d.then_close.is_some();
        let path = d.path.trim().to_string();
        let r = match d.kind {
            DialogKind::Open => self.open_project(&path).map(|_| ()).map_err(|e| AppError::refused(why_not_open(&e, &path))),
            DialogKind::FindProject => {
                if let Some(sought) = self.recents.looking_for.take() {
                    self.find_at(&sought, &path);
                }
                Ok(())
            }
            DialogKind::SaveOwnSettings => self.save_own_settings(&path, false).map_err(|e| AppError::refused(e.to_string())),
            DialogKind::OpenOwnSettings => self.read_own_settings(&path).map_err(|e| AppError::refused(e.to_string())),
            DialogKind::SaveAs => {
                let replace = d.confirmed_replace.as_deref() == Some(&path);
                match self.start_save_as(&path, replace) {
                    Err(ecad_engine::file::SaveAsError::Refused(ecad_engine::file::SaveAsRefused::Exists(t))) => {
                        d.confirmed_replace = Some(path.clone());
                        Err(AppError::refused(format!("{} already exists. Press Save again to replace it.", t.display())))
                    }
                    other => other.map_err(AppError::from),
                }
            }
        };
        match r {
            Ok(()) => self.once_copied(d.then_close),
            Err(e) => {
                // A failed save is shown in the dialog itself, not twice.
                self.dialogs.notice = None;
                d.error = Some(e.to_string());
                d.focused = false;
                self.files.dialog = Some(d);
            }
        }
        self.files.confirming_close = false;
        self.sync_keep_open();
    }

    pub(crate) fn hold_close(&mut self) {
        if self.files.held.is_some() || self.save_as_for_close() {
            // One question at a time: a further close request waits until this one is answered.
            self.cad.closing = None;
            return;
        }
        let Some(title) = self.cad.close_prompt().map(str::to_string) else { return };
        // Only a close that would lose work comes here: the file and the journal both cannot be written, or the
        // project is read-only and was changed.
        // The page view switches to the drawing it asks about, so the active document is that one.
        let owned = self.cad.session.state().is_ok_and(|st| self.cad.session.ext.owner_of(st.uid).is_some());
        if !owned {
            return; // a drawing with no project keeps the page view's own question
        }
        let Some(closing) = self.cad.closing.take() else { return };
        self.files.held = Some(Held { closing, title });
    }

    /// Follow the project's writes: the status bar shows when the last was, a Save As says its file at the command line,
    /// and a write that failed says so there (the status bar shows it until one works again).
    pub(crate) fn report_saves(&mut self) {
        let Some(p) = self.project.as_ref() else { return };
        let seen = self.seen.events;
        let Ok((new, path)) = p.read(&mut self.cad.session, |p, _| {
            // Most frames have nothing new.
            let new =
                p.events.last().is_some_and(|e| e.n >= seen).then(|| {
                    p.events.events().filter(|e| e.n >= seen).map(|e| (e.n, e.kind, e.command.clone(), e.message.clone())).collect::<Vec<_>>()
                });
            (new.unwrap_or_default(), p.path.clone().unwrap_or_default())
        }) else {
            return;
        };
        for (n, kind, command, message) in new {
            self.seen.events = n + 1;
            match kind {
                EventKind::Saved => {
                    if command.as_deref() == Some("saveas") {
                        let said = tr!("shell.files.saved_to_path", path = path.clone());
                        self.cad.session.echo(said.to_string());
                        if self.files.copying {
                            // A tool may be running: the line of its own prompt is left alone.
                            self.files.say = Some(tr!("shell.files.saved_as_name", name = crate::shell::status_bar::name_of(&path)));
                        } else {
                            self.say_in_passing(said.to_string());
                        }
                    }
                    if command.as_deref() == Some(NEW_FILE) {
                        self.files.say = Some(tr!("shell.files.saved_as_name", name = crate::shell::status_bar::name_of(&path)));
                    }
                    let h = crate::shell::host::host();
                    self.shell.saved_at = Some(((h.local_time)((h.now_ms)(), false), crate::shell::status_bar::Since::Saved));
                }
                EventKind::JournalFailed => self.cad.session.echo(tr!("shell.files.unsaved_work_is_not_being_kept", message = message.to_string())),
                EventKind::SaveFailed => {
                    self.cad.session.echo(tr!("shell.files.not_in_the_file_yet_message", message = message.to_string()));
                }
                _ => {}
            }
        }
    }

    /// Answer the close dialog (shown only when closing would lose work).
    /// - Save As: ask for a file, save there, then close; if that fails, the project stays open.
    /// - Close: export a snapshot (when enabled), then close without the changes.
    /// - Cancel: keep everything open.
    pub fn answer(&mut self, a: Answer) {
        let Some(held) = self.files.held.take() else { return };
        match a {
            Answer::Cancel => {
                self.cad.session.echo(tr!("shell.files.close_cancelled_the_ecad_project_stays"));
                self.sync_keep_open();
            }
            Answer::SaveAs => self.save_as_with(Some(held.closing)),
            Answer::Close => {
                if self.files.snapshots.is_some()
                    && let Err(e) = self.export_snapshot("discarded")
                {
                    self.cad.session.echo(tr!("shell.files.snapshot_not_written_e", e = e.to_string()));
                }
                self.cad.closing = Some(held.closing);
                self.cad.answer_close(Choice::Discard);
                if !self.project_open() {
                    self.cad.session.echo(tr!("shell.files.closed_without_the_changes"));
                }
            }
        }
    }

    /// Write a live inspector snapshot to the snapshot folder. Returns the file written.
    ///
    /// # Errors
    /// Snapshots are not enabled, there is no project, or writing failed.
    pub fn export_snapshot(&mut self, why: &str) -> Result<PathBuf, AppError> {
        let dir = self.files.snapshots.clone().ok_or(AppError::refused("snapshots are not enabled (start with --snapshots <dir>)"))?;
        // PowerShell and cmd pass `~` through unexpanded: it is the home folder, never a `~` folder.
        let dir = match dir.to_str() {
            Some(typed) => self.resolve(typed).map_err(AppError::from)?,
            None => dir,
        };
        let p = self.project.as_ref().ok_or(AppError::refused("there is no project"))?;
        let snap = p.snapshot(&mut self.cad.session, None)?;
        self.files.snapshot_count += 1;
        let path = ecad_engine::dev::snapshot::write_snapshot_file(
            &snap,
            &dir,
            why,
            self.files.snapshot_count,
            (crate::shell::host::host().now_ms)() / 1000,
        )
        .map_err(|e| AppError::refused(format!("{}: {e}", dir.display())))?;
        self.cad.session.echo(tr!(
            "shell.files.snapshot_written_path_note",
            path = path.display().to_string(),
            note = crate::text::label(SNAPSHOT_NOTE).to_string()
        ));
        Ok(path)
    }

    /// The window is closing: what is left goes into the file, and closing the page window closes the project again
    /// (`keep_open` off). When closing would lose work, a project whose page window was closed shows a page first, so
    /// the page view's quit asks about it.
    pub fn prepare_quit(&mut self) {
        if !self.project_open() {
            return;
        }
        let _ = self.write_last();
        self.set_keep_open(false);
        let loses = self.project.clone().is_some_and(|p| p.read(&mut self.cad.session, |p, _| p.closing_loses_work()).unwrap_or(false));
        if loses && !self.page_window_open() {
            let _ = self.show_page_window();
        }
    }

    /// Close the app as the window's close button does: [`App::prepare_quit`], then the page view's quit (which asks
    /// only when closing would lose work). Returns whether the close has to wait.
    pub fn request_quit(&mut self) -> bool {
        self.prepare_quit();
        let wait = self.cad.request_quit();
        self.after_logic();
        wait
    }

    /// Give the project `keep_open` (only when it differs from what it was given last).
    fn set_keep_open(&mut self, on: bool) {
        if self.files.keep_open == Some(on) {
            return;
        }
        if let Some(p) = &self.project
            && p.is_attached(&self.cad.session)
            && p.configure(&mut self.cad.session, |p| p.display.keep_open = on).is_ok()
        {
            self.files.keep_open = Some(on);
        }
    }

    /// `keep_open` is on except while a close of the project or a quit is being asked about.
    pub(crate) fn sync_keep_open(&mut self) {
        let closing = self.files.confirming_close || self.cad.closing.is_some() || self.files.held.is_some() || self.save_as_for_close();
        if !closing {
            self.set_keep_open(true);
        }
    }

    /// Close the project now: what is left goes into the file first, and it asks only when closing would lose work.
    pub fn close_project(&mut self) {
        if !self.project_open() {
            return;
        }
        if !self.page_window_open() && self.show_page_window().is_err() {
            return;
        }
        let owned = |t: &Self, uid: u64| t.cad.session.ext.owner_of(uid).is_some();
        let Some(i) = self.cad.session.docs.iter().position(|d| owned(self, d.uid)) else { return };
        self.picture_as_it_closes();
        let _ = self.write_last();
        self.set_keep_open(false);
        self.cad.request_close(Some(i));
        self.after_logic();
    }

    /// The project file's path without `.ecadproj`, or its name, for default output names.
    pub(crate) fn report_stem(&mut self) -> String {
        let Some(p) = self.project.clone() else { return "project".into() };
        p.read(&mut self.cad.session, |p, _| match &p.path {
            Some(path) => ecad_engine::without_extension(std::path::Path::new(path)),
            None => p.name.clone(),
        })
        .unwrap_or_else(|_| "project".into())
    }

    /// `name` in the folder for new projects, as typed (with the platform's separator; a trailing one when `name` is empty).
    pub(crate) fn in_default_folder(&self, name: &str) -> String {
        let chosen = self.shell.state.projects_folder.trim().trim_end_matches(['/', '\\']);
        let folder = if chosen.is_empty() { crate::shell::host::host().default_folder.as_str() } else { chosen };
        format!("{folder}{}{name}", std::path::MAIN_SEPARATOR)
    }

    /// The folder chosen for new projects when it is not there now.
    pub(crate) fn missing_projects_folder(&self) -> Option<String> {
        let chosen = self.shell.state.projects_folder.trim();
        (!chosen.is_empty() && !self.resolve(chosen).is_ok_and(|p| ecad_engine::file::is_folder(&p))).then(|| chosen.to_string())
    }

    /// A typed output path with `~` expanded.
    pub(crate) fn report_path(&self, path: &str) -> Result<String, AppError> {
        self.resolve(path.trim()).map(|p| p.to_string_lossy().into_owned()).map_err(AppError::from)
    }

    /// A typed path as a path: `~` is the home folder ([`App::files`]).
    ///
    /// # Errors
    /// The path starts with `~` and the home folder is not known.
    pub(crate) fn resolve(&self, typed: &str) -> Result<PathBuf, ecad_file::binding::PathError> {
        crate::shell::host::resolve(typed, self.files.home.as_deref())
    }

    /// A typed project path as the `.ecadproj` file it names: `~` resolved, `.ecadproj` added.
    ///
    /// # Errors
    /// As [`App::resolve`], or the path is not a file name.
    pub(crate) fn resolve_ecad(&self, typed: &str) -> Result<String, ecad_file::binding::PathError> {
        self.resolve(typed).and_then(|p| ecad_engine::normalize_resolved(&p))
    }
}
