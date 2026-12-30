//! The results of the tests as a PDF: which of them go in, what is done with those that have no result that counts, and the file.
//!
//! # Semantics
//! - It takes the place of **Tests** while it is open ([`view`]). What stood there is left as it is, and is there again when it is closed.
//! - The pages are the engine's ([`ecad_engine::simulation::report`]). They are made again when something they show was changed ([`Of`]), not in
//!   each frame, and what is shown is what is written.
//! - **How a test stands is said by [`super::super::stands`].** Outdated, stopped, never run or with its result no longer kept is not proven: a person
//!   says whether those run first, go in marked, or stay out.
//! - Those that run first run as **Run all** has them, and the file is written when they are over. One that cannot run goes in as not run, with why.
//! - A file that is there is named before it is written over. One that cannot be written changes nothing here.
//! - It is made by hand and kept nowhere: not in the project, in no output set, in no release.

mod view;

use std::collections::BTreeSet;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use ecad_electrical::checks::Sentence;
use ecad_electrical::circuits::simulation::printed::{not_kept, stopped};
use ecad_electrical::circuits::simulation::script::Script;
use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_electrical::releases::revisions;
use ecad_engine::export::{dxf, output_folder, output_stem, printbook};
use ecad_engine::simulation::batch::{Batch, cannot_run};
use ecad_engine::simulation::drawn::Drawn;
use ecad_engine::simulation::report::{Entered, Pages, Report, Standing};
use ecad_engine::simulation::results::{Mark, Ran, Since};
use ecad_store::disk;
use ecad_text_macros::tr;
use eframe::egui;

use super::named;
use crate::commands::ribbon::SimulationRun;
use crate::shell::app::App;
use crate::shell::home::when_words;
use crate::shell::ribbon::Greyed;
use crate::simulation::stands::Stands;

/// What is done with the tests that have no result that counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Unproven {
    #[default]
    RunFirst,
    AsTheyAre,
    LeaveOut,
}

/// A test as it stood when the pages were made.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    place: usize,
    name: String,
    notes: Option<String>,
    mark: Mark,
    stands: Stands,
    is_ticked: bool,
}

/// All that the pages show, as far as it can change while they are open.
#[derive(Debug, Clone, PartialEq)]
struct Of {
    rows: Vec<Row>,
    settings: Setup,
    drawing: Option<ecad_engine::simulation::results::DrawingAt>,
    unproven: Unproven,
    graphs: bool,
    sign: bool,
}

/// A test that has no result that counts, and why in the language shown.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Lacks {
    place: usize,
    name: String,
    why: String,
    /// What it is marked with on its page.
    mark: &'static str,
    can_run: bool,
}

/// The pages as they are now, and what was found on the way.
struct Made {
    of: Of,
    pages: Pages,
    lacks: Vec<Lacks>,
    /// The page each ticked test begins on, by its place in the list.
    begins: Vec<(usize, usize)>,
    /// Counts them, for the picture that is shown.
    serial: u64,
}

/// The picture of the page shown, with the pages, the page and the size it is of.
struct Picture {
    of: (u64, usize, [u32; 2]),
    texture: egui::TextureHandle,
    /// What the page says.
    words: String,
}

/// What came of writing the file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Wrote {
    Done(String),
    Failed(String),
}

/// The export while it is open.
pub(crate) struct Export {
    ticked: BTreeSet<usize>,
    unproven: Unproven,
    graphs: bool,
    sign: bool,
    /// The folder with what ends it, and the name.
    pub(crate) path: String,
    page: usize,
    made: Option<Made>,
    picture: Option<Picture>,
    /// The tests that run first are running.
    waits: bool,
    wrote: Option<Wrote>,
    /// The path that was looked at last, when, and since when a file is there.
    there: Option<(String, f64, Option<u64>)>,
    view: view::View,
}

/// How long a file is looked at no more, in seconds.
const LOOK_EVERY: f64 = 2.0;

/// Since when a file is at `path`, in milliseconds since 1970.
fn is_there(path: &str) -> Option<u64> {
    let changed = disk::modified(Path::new(path)).ok()?;
    let since = changed.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    u64::try_from(since.as_millis()).ok()
}

/// Whether a test that stands so has a result that counts.
fn is_proven(stands: &Stands) -> bool {
    match stands {
        Stands::Passed | Stands::Failed { .. } => true,
        Stands::NotRun { .. } | Stands::Running { .. } | Stands::Stopped { .. } | Stands::Outdated { .. } => false,
    }
}

impl App {
    /// The tests there are, but for the empty one that stands where there is none.
    fn tests_there(&self) -> impl Iterator<Item = usize> + '_ {
        let editor = &self.simulation.script;
        editor.tests.iter().enumerate().filter(|(_, t)| t.script != editor.none).map(|(i, _)| i)
    }

    /// Opens the export with every test ticked, or closes it.
    pub(super) fn toggle_export(&mut self) {
        if self.simulation.manage.export.is_some() {
            self.close_export();
            return;
        }
        let ticked: BTreeSet<usize> = self.tests_there().collect();
        self.simulation.manage.export = Some(Box::new(Export {
            ticked,
            unproven: Unproven::default(),
            graphs: true,
            sign: true,
            path: self.export_path(),
            page: 0,
            made: None,
            picture: None,
            waits: false,
            wrote: None,
            there: None,
            view: view::View::default(),
        }));
    }

    /// Closes it: Manage is as it was. Tests that ran for it stop.
    fn close_export(&mut self) {
        if self.simulation.manage.export.take().is_some_and(|export| export.waits) {
            self.simulation.manage.batch = None;
        }
    }

    /// Whether the export can be opened now, and why not.
    pub(super) fn export_enabled(&self) -> Result<(), Greyed> {
        if self.simulation.manage.export.is_some() {
            return Ok(());
        }
        let why = if self.simulation.script.at.is_some() {
            tr!("simulation.script.is_running")
        } else if self.tests_there().next().is_none() {
            tr!("simulation.export.no_tests")
        } else {
            return Ok(());
        };
        Err(Greyed::from(why))
    }

    /// Where the file goes when nothing else is said: beside the other exports of the project, by its drawing number and revision.
    fn export_path(&mut self) -> String {
        let read = self.project.clone().and_then(|p| {
            let of = |p: &ecad_engine::Project| {
                let rev = revisions::issued(p.ledger.document()).first().map(|rev| rev.rev().to_string());
                (output_folder(p), output_stem(p), rev)
            };
            p.read(&mut self.cad.session, |p, _| of(p)).ok()
        });
        let Some((folder, stem, rev)) = read else { return String::new() };
        let name = match rev {
            Some(rev) => tr!("simulation.export.file_name", name = stem, rev = rev),
            None => tr!("simulation.export.file_name_plain", name = stem),
        };
        let name = format!("{}.pdf", dxf::file_name("", "", &name).trim_end_matches(".dxf"));
        let folder: Option<PathBuf> = folder.or_else(|| self.resolve(&self.in_default_folder("")).ok());
        folder.map_or(name.clone(), |folder| folder.join(&name).to_string_lossy().into_owned())
    }

    /// How a test stands on the pages. `cannot`: what keeps one that has no result from running.
    fn standing(&self, stands: &Stands, cannot: &[Sentence], unproven: Unproven) -> Standing {
        let runs_first = unproven == Unproven::RunFirst && cannot.is_empty();
        match stands {
            Stands::Passed => Standing::Passed,
            Stands::Failed { .. } => Standing::Failed,
            Stands::NotRun { .. } | Stands::Running { .. } | Stands::Stopped { .. } | Stands::Outdated { .. } if runs_first => Standing::RunsFirst,
            Stands::Outdated { since, passed } => Standing::Outdated { since: *since, passed: *passed },
            Stands::Stopped { at } => Standing::NotRun { why: vec![stopped(at + 1)] },
            Stands::NotRun { .. } | Stands::Running { .. } => Standing::NotRun { why: cannot.to_vec() },
        }
    }

    /// What the pages are of now.
    fn export_of(&mut self, unproven: Unproven) -> Option<Of> {
        let settings = self.simulation_view().setup;
        let export = self.simulation.manage.export.as_ref()?;
        let row = |place: usize| {
            let test = self.simulation.script.tests.get(place)?;
            let (name, notes) = (test.script.test.clone(), test.script.notes.clone());
            Some(Row { place, name, notes, mark: test.mark, stands: self.stands(place), is_ticked: export.ticked.contains(&place) })
        };
        let rows = self.tests_there().filter_map(row).collect();
        let drawing = self.simulation.today.as_ref().map(|today| today.drawing.clone());
        Some(Of { rows, settings, drawing, unproven, graphs: export.graphs, sign: export.sign })
    }

    /// Makes the pages again where something they show was changed. `unproven`: what is done with the tests that have no result.
    fn make_export(&mut self, unproven: Unproven) {
        let Some(of) = self.export_of(unproven) else { return };
        if self.simulation.manage.export.as_ref().and_then(|e| e.made.as_ref()).is_some_and(|made| made.of == of) {
            return;
        }
        let (Some(project), Some(reading)) = (self.project.clone(), self.drawn()) else { return };
        let Ok(doc) = project.read(&mut self.cad.session, |p, _| p.ledger.shared()) else { return };
        // Read apart: a test can begin with another supply.
        let mut ground = Drawn::new(doc, of.settings.supply, &of.settings.kinds);
        let (mut tests, mut left_out, mut lacks) = (Vec::new(), Vec::new(), Vec::new());
        let mut places = Vec::new();
        for row in &of.rows {
            let Some(entry) = self.simulation.script.tests.get(row.place) else { continue };
            if !row.is_ticked {
                left_out.push(row.name.clone());
                continue;
            }
            let ran = entry.kept.ran.as_ref().and_then(|ran| self.simulation.manage.results.run_of(&row.name, ran));
            // A result that is not kept any more proves nothing on paper.
            let is_kept = ran.is_some();
            let is_proven = is_proven(&row.stands) && is_kept;
            let cannot = if is_proven {
                Vec::new()
            } else {
                let has_twin = of.rows.iter().filter(|other| other.name == row.name).count() > 1;
                cannot_run(&mut ground, &entry.script, has_twin, &of.settings)
            };
            let stands = match self.standing(&row.stands, &cannot, unproven) {
                Standing::Passed | Standing::Failed if !is_kept && unproven == Unproven::RunFirst && cannot.is_empty() => Standing::RunsFirst,
                stands => stands,
            };
            if !is_proven {
                lacks.push(lack(row, is_kept, &cannot));
                if unproven == Unproven::LeaveOut {
                    left_out.push(row.name.clone());
                    continue;
                }
            }
            places.push(row.place);
            tests.push(Entered::new(&entry.script, stands, ran));
        }
        let made_ms = (crate::shell::host::host().now_ms)();
        let report = Report { tests, left_out, settings: of.settings.clone(), made_ms, graphs: of.graphs, sign: of.sign };
        let Ok(pages) = project.read(&mut self.cad.session, |p, _| p.report_pages(&report, &reading.drawn)) else { return };
        let begins = places.into_iter().zip(pages.begins().iter().copied()).collect();
        let Some(export) = &mut self.simulation.manage.export else { return };
        let serial = export.made.as_ref().map_or(0, |made| made.serial) + 1;
        export.page = export.page.min(pages.count().saturating_sub(1));
        export.made = Some(Made { of, pages, lacks, begins, serial });
    }

    /// What the export does in a frame before it is shown: where the tests that ran first are over, the file is written; stopped, it is not.
    pub(super) fn export_goes_on(&mut self, is_over: bool) {
        let is_stopped = self.simulation.manage.batch.is_none();
        let Some(export) = &mut self.simulation.manage.export else { return };
        if export.waits && (is_over || is_stopped) {
            export.waits = false;
            if is_over {
                // What could not run goes in as it is.
                self.write_export(Unproven::AsTheyAre);
            }
        }
    }

    /// Writes the file, after running the tests that are to run first.
    pub(super) fn export_now(&mut self) {
        let Some(export) = &mut self.simulation.manage.export else { return };
        export.wrote = None;
        let path = export.path.trim().to_string();
        let now = is_there(&path);
        let named = export.there.as_ref().filter(|(at, ..)| *at == path).and_then(|(.., since)| *since);
        export.there = Some((path.clone(), 0.0, now));
        if let Some(since) = now.filter(|_| now != named) {
            // It was not there when the person read what is written.
            export.wrote = Some(Wrote::Failed(tr!("simulation.export.came_there", when = when_words(since))));
            return;
        }
        let first: Vec<usize> = match (&export.made, export.unproven) {
            (Some(made), Unproven::RunFirst) => made.lacks.iter().filter(|lack| lack.can_run).map(|lack| lack.place).collect(),
            (Some(_) | None, _) => Vec::new(),
        };
        if first.is_empty() {
            let unproven = if export.unproven == Unproven::RunFirst { Unproven::AsTheyAre } else { export.unproven };
            self.write_export(unproven);
            return;
        }
        let tests: Vec<Script> = first.iter().filter_map(|i| self.simulation.script.tests.get(*i)).map(|t| t.script.clone()).collect();
        let is_begun = self.run_tests_apart(&tests);
        if let Some(export) = &mut self.simulation.manage.export {
            export.waits = is_begun;
        }
    }

    /// Makes the pages as they go into the file, and writes it.
    fn write_export(&mut self, unproven: Unproven) {
        // As of this moment.
        if let Some(export) = &mut self.simulation.manage.export {
            export.made = None;
        }
        self.read_today();
        self.make_export(unproven);
        let Some(export) = &mut self.simulation.manage.export else { return };
        let path = export.path.trim().to_string();
        let Some(made) = &export.made else {
            export.wrote = Some(Wrote::Failed(tr!("simulation.manage.busy").to_string()));
            return;
        };
        let done = made.pages.pdf().and_then(|bytes| printbook::write_file(&path, &bytes));
        export.there = None;
        export.wrote = Some(match done {
            Ok(()) => Wrote::Done(tr!("publish.wrote_path", path = path)),
            Err(why) => {
                // The path stands before what the system says already.
                let why = why.to_string();
                let why = why.strip_prefix(&format!("{path}: ")).unwrap_or(&why).to_string();
                Wrote::Failed(tr!("simulation.export.not_written", path = path, why = why.trim_end_matches('.').to_string()))
            }
        });
    }

    /// Runs `tests` without the page, as **Run all** does. Whether they began.
    pub(super) fn run_tests_apart(&mut self, tests: &[Script]) -> bool {
        self.simulation.manage.refused = None;
        let view = self.simulation_view();
        let (settings, rows) = (view.setup, view.graph);
        let Some(doc) = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.ledger.shared()).ok()) else { return false };
        let batch = Batch::all(Drawn::new(doc, settings.supply, &settings.kinds), tests, &settings, &rows);
        self.note_not_run(batch.not_run());
        self.simulation.manage.batch = self.tests_on(batch.tests()).map(|on| (batch, on));
        self.simulation.manage.batch.is_some()
    }

    /// The path the system's dialog gave.
    pub(crate) fn export_to(&mut self, path: String) {
        if let Some(export) = &mut self.simulation.manage.export {
            (export.path, export.wrote, export.there) = (path, None, None);
        }
    }

    /// The path the export has, to begin the system's dialog with.
    pub(crate) fn export_at(&self) -> Option<PathBuf> {
        let path = self.simulation.manage.export.as_ref()?.path.trim();
        (!path.is_empty()).then(|| PathBuf::from(path))
    }

    /// The buttons beside the export change which tests there are: it is closed for them.
    pub(super) fn closes_export(&mut self, run: SimulationRun) {
        if matches!(run, SimulationRun::NewTest | SimulationRun::CopyTest | SimulationRun::DeleteTest | SimulationRun::LoadTests) {
            self.close_export();
        }
    }
}

/// Why the test of `row` has no result that counts, in the language shown.
fn lack(row: &Row, is_kept: bool, cannot: &[Sentence]) -> Lacks {
    let not_run = tr!("simulation.script.not_run").to_string();
    let (mut why, mark) = match &row.stands {
        Stands::Outdated { since: Since::Drawing, .. } => (tr!("simulation.export.since_drawing").to_string(), tr!("printed.simulation.old_drawing")),
        Stands::Outdated { since: Since::Test, .. } => (tr!("simulation.export.since_test").to_string(), tr!("printed.simulation.old_test")),
        Stands::Outdated { since: Since::Settings, .. } => {
            (tr!("simulation.export.since_settings").to_string(), tr!("printed.simulation.old_settings"))
        }
        Stands::Stopped { at } => (tr!("simulation.script.stopped", step = at + 1), tr!("printed.simulation.not_run")),
        Stands::Passed | Stands::Failed { .. } if !is_kept => (crate::text::said(&not_kept()), tr!("printed.simulation.not_run")),
        Stands::NotRun { .. } | Stands::Running { .. } | Stands::Passed | Stands::Failed { .. } => (not_run, tr!("printed.simulation.not_run")),
    };
    if !cannot.is_empty() {
        let reasons = cannot.iter().map(crate::text::said).collect::<Vec<_>>().join("; ");
        let cannot = tr!("simulation.export.cannot_run", why = reasons);
        why = if matches!(row.stands, Stands::NotRun { .. }) { cannot } else { format!("{why}; {cannot}") };
    }
    // An old result that is no more kept has nothing to show.
    let mark = if is_kept { mark } else { tr!("printed.simulation.not_run") };
    Lacks { place: row.place, name: named(&row.name).to_string(), why, mark, can_run: cannot.is_empty() }
}

/// The path of a file as the folder with what ends it, and the name.
fn parted(path: &str) -> (String, String) {
    let at = path.rfind(['/', '\\']).map_or(0, |i| i + 1);
    (path.get(..at).unwrap_or_default().to_string(), path.get(at..).unwrap_or_default().to_string())
}

fn joined(folder: &str, name: &str) -> String {
    let ends = folder.is_empty() || folder.ends_with(['/', '\\']);
    if ends { format!("{folder}{name}") } else { format!("{folder}{MAIN_SEPARATOR}{name}") }
}

/// The run a test was in and its place there.
pub(super) type InRun = (Arc<Ran>, usize);
