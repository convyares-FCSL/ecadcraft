//! Creating and opening a project.

use std::sync::OnceLock;

use ecad_model::{Library, LibraryId};

use crate::ProjectError;
use crate::project::*;

/// What a project with no file starts from: its ledger, ID streams, ID, layer `0`, and the head it
/// counts as unsaved from.
pub(crate) struct Fresh {
    pub(crate) ledger: Ledger,
    pub(crate) ids: IdAllocator,
    pub(crate) id: ProjectId,
    pub(crate) layer: LayerId,
    pub(crate) baseline: u64,
}

/// The libraries a new project starts with, as it takes them: made once.
fn of_program() -> Result<&'static [(LibraryId, Library)], ProjectError> {
    static TAKEN: OnceLock<Result<Vec<(LibraryId, Library)>, ecad_electrical::CmdError>> = OnceLock::new();
    let taken = TAKEN.get_or_init(|| ecad_electrical::libraries::of_program(&ecad_drawing_style::REGISTRY));
    taken.as_deref().map_err(|e| ProjectError::refused(e.to_string()))
}

impl Project {
    /// Create a project with one page, open that page in `s`, and attach the project as its owner.
    ///
    /// # Errors
    /// Projection failure (not expected for an empty project).
    pub fn create(s: &mut Session, name: &str, seed: u64) -> Result<ProjectHandle, ProjectError> {
        Self::create_with(s, name, seed, Persistence::TestStore)
    }

    /// [`Project::create`] with a chosen [`Persistence`]. It remembers no cable views until the
    /// caller gives it a settings folder (`display.view_settings`, through
    /// [`crate::ProjectHandle::configure`]).
    ///
    /// # Errors
    /// Projection failure (not expected for an empty project).
    pub fn create_with(s: &mut Session, name: &str, seed: u64, persistence: Persistence) -> Result<ProjectHandle, ProjectError> {
        let mut ids = IdAllocator::seeded(seed);
        let mut ledger = Ledger::new(seed.rotate_left(32));
        let (page, layer): (PageId, LayerId) = (ids.fresh(), ids.fresh());
        let mut ops = ecad_electrical::libraries::taking(ledger.document(), of_program()?);
        ops.extend([
            // The first page is numbered 1: stored, so moving pages never
            // renumbers it.
            Op::AddPage { id: page, page: first_page()?, index: 0 },
            Op::AddLayer { id: layer, layer: Layer { name: ecad_model::text!(ecad_model::LayerName, "0") } },
            // The length unit is recorded at creation.
            Op::SetProjectSettings {
                before: ProjectSettings::default(),
                after: ProjectSettings { length_unit: LengthUnit::Millimetre, ..ProjectSettings::default() },
            },
        ]);
        ledger.commit_at(Author::User, "New project", ops, now_ms())?;
        let baseline = ledger.head();
        let id: ProjectId = ids.fresh();
        Self::assemble(s, name, Fresh { ledger, ids, id, layer, baseline }, persistence, &[page])
    }

    /// A project with no file from `fresh`, its pages in `pages` (the first is opened in `s`),
    /// attached as their owner.
    pub(crate) fn assemble(
        s: &mut Session, name: &str, fresh: Fresh, persistence: Persistence, pages: &[PageId],
    ) -> Result<ProjectHandle, ProjectError> {
        Self::gather(name, fresh, persistence, pages)?.show(s).map(|(p, _)| p)
    }

    /// As [`Project::assemble`], with none of its pages open yet: it needs no session.
    pub(crate) fn gather(name: &str, fresh: Fresh, persistence: Persistence, pages: &[PageId]) -> Result<Opening, ProjectError> {
        let Fresh { ledger, ids, id, layer, baseline } = fresh;
        let derived = views_for(ledger.document());
        let project = Arc::new(Mutex::new(Project {
            name: name.to_string(),
            path: None,
            ledger,
            ids,
            id,
            pages: BTreeMap::new(),
            events: EventLog::default(),
            clips: BTreeMap::new(),
            oops: crate::translate::oops::Records::default(),
            faults: Faults::default(),
            tolerance: 1e-6,
            default_layer: layer,
            me: Weak::new(),
            conflicts: Vec::new(),
            last_refusal: None,
            merge_cache: None,
            derived,
            storage: super::parts::Storage {
                save_as: Default::default(),
                autosave: Default::default(),
                history_check: Default::default(),
                daily_copy: Default::default(),
                store: MemoryStore::default(),
                file: ecad_file::binding::Binding::default(),
                open_report: None,
                updated: None,
                persistence,
                baseline,
                unsaved_marker: Arc::new(Drawing::new_metric()),
                images: Default::default(),
                exchange_folder: None,
                from_3d: Default::default(),
                journal: super::journal::Link::default(),
                started: Default::default(),
                open_plain: true,
            },
            display: super::parts::Display {
                views: BTreeSet::new(),
                sheet: &ecad_model::palette::sheet::PAPER,
                extras: Default::default(),
                show_points: true,
                join_in_line: None,
                view_settings: crate::cables::views::Settings::none(),
                libraries: crate::libraries::Shelf::new(crate::cables::views::Settings::none()),
                said_not_remembered: false,
                keep_open: false,
                active: None,
                page_views: HashMap::new(),
                sheets: HashMap::new(),
                goto_ring: None,
                shown: None,
                trial: None,
                plc: Default::default(),
                revision_view: None,
                sample: false,
                comparison: None,
            },
            counts: super::parts::Counts {
                changes: std::collections::VecDeque::new(),
                change_count: 0,
                page_list_version: 0,
                frame_builds: 0,
                checks_compared: 0,
                projections: 0,
                spent: Default::default(),
                branch_gen: 0,
            },
            warm: crate::warm::Warm::default(),
            frame: super::parts::FrameCache { drawn: None, stale: false, models: (None, 0), as_of: Default::default(), pending_known: false },
            indexes: super::parts::Indexes {
                tag_high: ecad_electrical::devices::tags::TagHigh::default(),
                designation_uses: ecad_electrical::locations::designations::Uses::default(),
                facing: Default::default(),
                obstacles: Default::default(),
            },
            defaults: super::parts::Defaults::default(),
            asks: super::parts::AppAsks {
                open_reports: false,
                agent_access_request: None,
                agent_access_status: None,
                agent_session_request: None,
                agent_session_status: None,
                confirm_issue_undo: false,
                issue_undo_question: None,
                confirm_merge_undo: false,
                merge_undo_question: None,
                before_step: None,
                core_apart: None,
            },
            caller: super::parts::Caller {
                author: Author::User,
                tx_budget: None,
                dry_run: false,
                reply_only: false,
                control: crate::agent::control::Control::default(),
            },
        }));
        let mut p = crate::access::try_lock(&project)?;
        p.me = Arc::downgrade(&project);
        // Read the history once, so tag numbering never reads the log during a prompt.
        p.catch_up_tags();
        p.find_lost_images();
        p.pages = pages.iter().map(|p| (*p, PageView::default())).collect();
        drop(p);
        Ok(Opening { project, summary: String::new(), first: pages.first().copied() })
    }

    /// Reopen a project from a copy of the test store's bytes ([`MemoryStore::bytes`]), from its
    /// latest snapshot. A damaged file opens read-only at the last state that verifies;
    /// the report is kept in the storage's `open_report` ([`Project::storage`]).
    ///
    /// # Errors
    /// The bytes are not a project file this build supports, or the project cannot be shown.
    pub(crate) fn open_from(s: &mut Session, name: &str, bytes: Vec<u8>, seed: u64) -> Result<ProjectHandle, ProjectError> {
        let backend = MemoryBackend::from_bytes(bytes);
        let store = ecad_file::Store::with_backend(backend.clone())?;
        let opened = ecad_file::Project::open(store, seed, &writer())?;
        let (file, ledger, report) = (opened.project, opened.ledger, opened.report);
        let id = file.project_id();
        let tag_high = file.base_tag_high().clone();
        let default_layer = ledger.document().drawing_layer().ok_or(ProjectError::refused("no layer 0"))?;
        let pages: Vec<PageId> = ledger.document().page_order().to_vec();
        // A fresh ID stream even when the caller reuses the creation seed.
        let ids = IdAllocator::seeded_after(seed, ledger.log().last().map_or(0, |t| t.id.0) ^ u128::from(ledger.head()));
        let baseline = ledger.head();
        let derived = views_for(ledger.document());
        let project = Arc::new(Mutex::new(Project {
            name: name.to_string(),
            path: None,
            ledger,
            ids,
            id,
            pages: pages.iter().map(|p| (*p, PageView::default())).collect(),
            events: EventLog::default(),
            clips: BTreeMap::new(),
            oops: crate::translate::oops::Records::default(),
            faults: Faults::default(),
            tolerance: 1e-6,
            default_layer,
            me: Weak::new(),
            conflicts: Vec::new(),
            last_refusal: None,
            merge_cache: None,
            derived,
            storage: super::parts::Storage {
                save_as: Default::default(),
                autosave: Default::default(),
                history_check: Default::default(),
                daily_copy: Default::default(),
                store: MemoryStore { backend, project: Some(Box::new(file)) },
                file: ecad_file::binding::Binding::default(),
                open_report: Some(report),
                updated: None,
                persistence: Persistence::TestStore,
                baseline,
                unsaved_marker: Arc::new(Drawing::new_metric()),
                images: Default::default(),
                exchange_folder: None,
                from_3d: Default::default(),
                journal: super::journal::Link::default(),
                started: Default::default(),
                open_plain: true,
            },
            display: super::parts::Display {
                views: BTreeSet::new(),
                sheet: &ecad_model::palette::sheet::PAPER,
                extras: Default::default(),
                show_points: true,
                join_in_line: None,
                view_settings: crate::cables::views::Settings::none(),
                libraries: crate::libraries::Shelf::new(crate::cables::views::Settings::none()),
                said_not_remembered: false,
                keep_open: false,
                active: None,
                page_views: HashMap::new(),
                sheets: HashMap::new(),
                goto_ring: None,
                shown: None,
                trial: None,
                plc: Default::default(),
                revision_view: None,
                sample: false,
                comparison: None,
            },
            counts: super::parts::Counts {
                changes: std::collections::VecDeque::new(),
                change_count: 0,
                page_list_version: 0,
                frame_builds: 0,
                checks_compared: 0,
                projections: 0,
                spent: Default::default(),
                branch_gen: 0,
            },
            warm: crate::warm::Warm::default(),
            frame: super::parts::FrameCache { drawn: None, stale: false, models: (None, 0), as_of: Default::default(), pending_known: false },
            indexes: super::parts::Indexes {
                tag_high: ecad_electrical::devices::tags::TagHigh::starting_at(tag_high),
                designation_uses: ecad_electrical::locations::designations::Uses::default(),
                facing: Default::default(),
                obstacles: Default::default(),
            },
            defaults: super::parts::Defaults::default(),
            asks: super::parts::AppAsks {
                open_reports: false,
                agent_access_request: None,
                agent_access_status: None,
                agent_session_request: None,
                agent_session_status: None,
                confirm_issue_undo: false,
                issue_undo_question: None,
                confirm_merge_undo: false,
                merge_undo_question: None,
                before_step: None,
                core_apart: None,
            },
            caller: super::parts::Caller {
                author: Author::User,
                tx_budget: None,
                dry_run: false,
                reply_only: false,
                control: crate::agent::control::Control::default(),
            },
        }));
        let mut p = crate::access::try_lock(&project)?;
        p.me = Arc::downgrade(&project);
        // Read the history once, so tag numbering never reads the log during a prompt.
        p.catch_up_tags();
        p.find_lost_images();
        if let Some(first) = pages.first() {
            p.open_page(&mut Pages(s), *first)?;
        }
        drop(p);
        Ok(ProjectHandle::new(project))
    }

    /// Open a project file from disk (`Persistence::File`): take its writer lock and replay it.
    /// A damaged file opens its verified prefix read-only; a file another session is
    /// editing opens read-only. Either can be saved as another file. Returns the handle and what
    /// opening found, in words (also recorded as a [`EventKind::ProjectOpened`] event). Cable
    /// views are not remembered: [`Project::open_file_in`] remembers them in a settings folder.
    ///
    /// # Errors
    /// [`crate::file::ProjectFileError`]: the path is refused, there is no file, it is not a project, it is too
    /// damaged to show anything, it is of another version, another
    /// session holds it so it cannot be read, or the system refuses access.
    pub fn open_file(s: &mut Session, path: &str, seed: u64) -> Result<(ProjectHandle, String), crate::file::ProjectFileError> {
        Self::open_file_in(s, path, seed, crate::cables::views::Settings::none())
    }

    /// [`Project::open_file`], remembering cable views in `settings`: the program's settings folder
    /// for this user, or a folder of a test's own. The views remembered for the project are read
    /// here; an unusable settings file adds [`crate::cables::views::UNREADABLE`] to what
    /// opening reports and never fails the open.
    ///
    /// # Errors
    /// As [`Project::open_file`].
    pub fn open_file_in(
        s: &mut Session, path: &str, seed: u64, settings: crate::cables::views::Settings,
    ) -> Result<(ProjectHandle, String), crate::file::ProjectFileError> {
        Self::open_file_with(s, path, seed, settings, false)
    }

    /// [`Project::open_file_in`], for reading only when `reading`: no writer lock is taken and
    /// the file is never changed (an agent with writes off).
    ///
    /// # Errors
    /// As [`Project::open_file`].
    pub fn open_file_with(
        s: &mut Session, path: &str, seed: u64, settings: crate::cables::views::Settings, reading: bool,
    ) -> Result<(ProjectHandle, String), crate::file::ProjectFileError> {
        Self::read_file(path, seed, settings, reading)?.attach(s)
    }

    /// The part of [`Project::open_file_with`] that needs no session: the file read, replayed and checked, and
    /// the journal looked at. It may run off the UI thread (the app opens a project on its background pool);
    /// [`Opening::attach`] then shows the first page in the session.
    ///
    /// # Errors
    /// As [`Project::open_file`].
    pub fn read_file(
        path: &str, seed: u64, settings: crate::cables::views::Settings, reading: bool,
    ) -> Result<Opening, crate::file::ProjectFileError> {
        use crate::file::ProjectFileError as E;
        let path = crate::file::normalize(path)?;
        let mut o = if reading {
            ecad_file::binding::Binding::open_read_only(&path, seed, &writer())
        } else {
            ecad_file::binding::Binding::open(&path, seed, &writer())
        }
        .map_err(|e| {
            // Work that never reached a file that is lost is still in the journal beside it.
            let beside = ecad_file::journal::beside(std::path::Path::new(&path));
            match E::from(e) {
                E::Damaged(m) if ecad_store::disk::is_file(&beside) => {
                    E::Damaged(format!("{m}. The changes not yet in it are kept in {}: leave that file where it is", beside.display()))
                }
                e => e,
            }
        })?;
        let mut ledger = o.ledger;
        // Words in values that stay text: read once on open, never per commit.
        o.binding.refuse_unknown_words(ecad_electrical::checks::words_check::check(ledger.document(), &ecad_drawing_style::REGISTRY));
        // Work the file did not get is put back from the journal before anything is shown.
        let back = super::journal::bring_back(&o.binding, o.updated.as_ref(), settings.dir(), &mut ledger, seed.rotate_left(32));
        let default_layer = ledger.document().drawing_layer().ok_or_else(|| E::Other("no layer 0".into()))?;
        let pages: Vec<PageId> = ledger.document().page_order().to_vec();
        // A fresh ID stream for this session, never reissuing the file's IDs.
        let ids = IdAllocator::seeded_after(seed, ledger.log().last().map_or(0, |t| t.id.0) ^ u128::from(ledger.head()));
        let baseline = ledger.head();
        let mut summary = vec![format!("Opened {path}.")];
        let damaged = o.report.damaged_sentence(|t| crate::history::full_time(Some(t)));
        if damaged.is_none() && (o.report.damage.is_some() || o.report.repaired) {
            summary.push(o.report.describe());
        }
        // What a person has to know before going on; the rest is said in passing.
        let mut plain = summary.len() == 1 && damaged.is_none();
        if let Some(updated) = &o.updated {
            plain = false;
            summary.push(updated.sentence());
        }
        let file = o.binding.status();
        if let Some(said) = damaged {
            summary.push(said);
        } else if let Some(r) = file.read_only {
            plain &= file.open_elsewhere;
            summary.push(format!("Opened read-only: {r}. Save As can save a copy."));
        }
        // Cable views remembered by this user; IDs not at the head are ignored.
        let loaded = settings.load(o.project);
        if loaded.unreadable {
            plain = false;
            summary.push(crate::cables::views::UNREADABLE.into());
        }
        let views: BTreeSet<CableId> = loaded.fan.into_iter().filter(|k| ledger.document().cables().contains_key(k)).collect();
        let summary = summary.join("\n");
        let derived = views_for(ledger.document());
        let project = Arc::new(Mutex::new(Project {
            name: file_stem(&path),
            path: Some(path.clone()),
            ledger,
            ids,
            id: o.project,
            pages: pages.iter().map(|p| (*p, PageView::default())).collect(),
            events: EventLog::default(),
            clips: BTreeMap::new(),
            oops: crate::translate::oops::Records::default(),
            faults: Faults::default(),
            tolerance: 1e-6,
            default_layer,
            me: Weak::new(),
            conflicts: Vec::new(),
            last_refusal: None,
            merge_cache: None,
            derived,
            storage: super::parts::Storage {
                save_as: Default::default(),
                autosave: Default::default(),
                history_check: Default::default(),
                daily_copy: Default::default(),
                store: MemoryStore::default(),
                file: o.binding,
                open_report: Some(o.report),
                updated: o.updated,
                persistence: Persistence::File,
                baseline,
                unsaved_marker: Arc::new(Drawing::new_metric()),
                images: Default::default(),
                exchange_folder: None,
                from_3d: Default::default(),
                journal: super::journal::Link::default(),
                started: Default::default(),
                open_plain: true,
            },
            display: super::parts::Display {
                views: BTreeSet::new(),
                sheet: &ecad_model::palette::sheet::PAPER,
                extras: Default::default(),
                show_points: true,
                join_in_line: None,
                view_settings: crate::cables::views::Settings::none(),
                libraries: crate::libraries::Shelf::new(crate::cables::views::Settings::none()),
                said_not_remembered: false,
                keep_open: false,
                active: None,
                page_views: HashMap::new(),
                sheets: HashMap::new(),
                goto_ring: None,
                shown: None,
                trial: None,
                plc: Default::default(),
                revision_view: None,
                sample: false,
                comparison: None,
            },
            counts: super::parts::Counts {
                changes: std::collections::VecDeque::new(),
                change_count: 0,
                page_list_version: 0,
                frame_builds: 0,
                checks_compared: 0,
                projections: 0,
                spent: Default::default(),
                branch_gen: 0,
            },
            warm: crate::warm::Warm::default(),
            frame: super::parts::FrameCache { drawn: None, stale: false, models: (None, 0), as_of: Default::default(), pending_known: false },
            indexes: super::parts::Indexes {
                tag_high: ecad_electrical::devices::tags::TagHigh::starting_at(std::mem::take(&mut o.tag_high)),
                designation_uses: ecad_electrical::locations::designations::Uses::default(),
                facing: Default::default(),
                obstacles: Default::default(),
            },
            defaults: super::parts::Defaults::default(),
            asks: super::parts::AppAsks {
                open_reports: false,
                agent_access_request: None,
                agent_access_status: None,
                agent_session_request: None,
                agent_session_status: None,
                confirm_issue_undo: false,
                issue_undo_question: None,
                confirm_merge_undo: false,
                merge_undo_question: None,
                before_step: None,
                core_apart: None,
            },
            caller: super::parts::Caller {
                author: Author::User,
                tx_budget: None,
                dry_run: false,
                reply_only: false,
                control: crate::agent::control::Control::default(),
            },
        }));
        let mut p = crate::access::try_lock(&project).map_err(|e| E::Other(e.to_string()))?;
        p.me = Arc::downgrade(&project);
        // Read the history once, so tag numbering never reads the log during a prompt.
        p.catch_up_tags();
        p.find_lost_images();
        p.display.views = views;
        p.display.view_settings = settings;
        let mut summary = summary;
        p.storage.open_plain = plain && back.problems.is_empty();
        for line in back.line.iter().chain(&back.problems) {
            summary.push('\n');
            summary.push_str(line);
        }
        p.journal_resume(back);
        p.start_history_check();
        let head = p.ledger.head();
        let branch = crate::history::current(&p);
        p.storage.started.insert(branch, head);
        p.events.record(EventKind::ProjectOpened, None, head, None, summary.clone());
        drop(p);
        Ok(Opening { project, summary, first: pages.first().copied() })
    }
}

/// A project read from its file ([`Project::read_file`]), or made from another one ([`crate::template::make`]), and not yet
/// shown in a session.
pub struct Opening {
    project: Arc<Mutex<Project>>,
    summary: String,
    first: Option<PageId>,
}

impl Opening {
    /// What was read is a sample to look round in ([`crate::samples`]): nothing in it can be changed. Opening it asks
    /// nothing of the person unless it is damaged.
    pub(crate) fn as_sample(&mut self) -> Result<(), crate::file::ProjectFileError> {
        let mut p = crate::access::try_lock(&self.project).map_err(|e| crate::file::ProjectFileError::Other(e.to_string()))?;
        p.display.sample = true;
        if p.storage.open_report.as_ref().is_none_or(|r| r.damage.is_none()) {
            p.storage.open_plain = true;
            self.summary = self.summary.lines().next().unwrap_or_default().to_string();
        }
        Ok(())
    }

    /// Show the project's first page in `s`: the handle, and what opening found, in words.
    ///
    /// # Errors
    /// The first page cannot be shown.
    pub fn attach(self, s: &mut Session) -> Result<(ProjectHandle, String), crate::file::ProjectFileError> {
        self.show(s).map_err(|e| crate::file::ProjectFileError::Other(e.to_string()))
    }

    fn show(self, s: &mut Session) -> Result<(ProjectHandle, String), ProjectError> {
        if let Some(first) = self.first {
            crate::access::try_lock(&self.project)?.open_page(&mut Pages(s), first)?;
        }
        Ok((ProjectHandle::new(self.project), self.summary))
    }
}

// An opening is read on the background pool and handed back to the UI thread.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<Opening>();
};
