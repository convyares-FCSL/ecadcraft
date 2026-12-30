//! The tab **Results**: how each test went, the pages of that as they print, and the PDF of them.
//!
//! # Semantics
//! - It shows the last run of each test, or an earlier run as it went then ([`Which`]). A run that is over is shown at once, as the last one.
//! - What is ticked goes into the PDF. A tick belongs to the test and stays while others come and go; those of an earlier run are that run's.
//! - The pages are the engine's ([`ecad_engine::simulation::report`]). They are made again when something they show was changed ([`Of`]), not in
//!   each frame, and what is shown is what is written. A test that does not go in can be read all the same: its page stands apart.
//! - **How a test stands is said by [`super::super::stands`].** Outdated, stopped, never run or with its result no longer kept is not proven: a person
//!   says whether those run first, go in marked, or stay out.
//! - Those that run first run as **Run all** has them, and the file is written when they are over. One that cannot run goes in as not run, with why.
//!   In an earlier run nothing can be run: that choice leads back to the last run of each.
//! - A file that is there is named before it is written over. One that cannot be written changes nothing here.
//! - It is made by hand and kept nowhere: not in the project, in no output set, in no release.

mod view;

use std::collections::BTreeSet;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use ecad_electrical::checks::{Fill, Sentence};
use ecad_electrical::releases::revisions;
use ecad_engine::export::{dxf, output_folder, output_stem, printbook};
use ecad_engine::simulation::batch::{Batch, cannot_run};
use ecad_engine::simulation::drawn::Drawn;
use ecad_engine::simulation::report::{Entered, Pages, Report, Standing};
use ecad_engine::simulation::results::{Came, DrawingAt, Mark, Ran, Since};
use ecad_simulation::printed::{not_kept, stopped};
use ecad_simulation::script::Script;
use ecad_simulation::setup::Setup;
use ecad_store::disk;
use ecad_text_macros::tr;
use eframe::egui;

use super::named;
use crate::shell::app::App;
use crate::shell::home::when_words;
use crate::simulation::stands::Stands;

/// What is done with the tests that have no result that counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Unproven {
    #[default]
    RunFirst,
    AsTheyAre,
    LeaveOut,
}

/// Which results are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Which {
    /// The last run of each test.
    #[default]
    Last,
    /// The run that was over then, in milliseconds since 1970.
    Run(u64),
}

/// A test as it stood when the pages were made.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    /// Its place among the tests there are, or in the run that is shown.
    place: usize,
    name: String,
    notes: Option<String>,
    steps: usize,
    /// What it did when it ran, or does now.
    mark: Option<Mark>,
    stands: Stands,
    /// When the run was that it is of, where that is kept.
    when_ms: Option<u64>,
    is_ticked: bool,
}

/// All that the pages show, as far as it can change while they are seen.
#[derive(Debug, Clone, PartialEq)]
struct Of {
    which: Which,
    rows: Vec<Row>,
    settings: Setup,
    drawing: Option<DrawingAt>,
    unproven: Unproven,
    graphs: bool,
    sign: bool,
}

/// Where a person is on the pages: on those of a test or on the summary, and how many pages on from the first of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct At {
    test: Option<usize>,
    page: usize,
}

/// The tests of an earlier run, as they ran. `None`: nothing is kept of what it did.
type AsRan = Vec<Option<Script>>;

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
    /// The page each test that is in them begins on, by its place in the list.
    begins: Vec<(usize, usize)>,
    /// Counts them, for the picture that is shown.
    serial: u64,
}

impl Made {
    /// The pages of the test at `place`, or of the summary: the first, and the one after the last.
    fn room_of(&self, place: Option<usize>) -> Option<[usize; 2]> {
        let first = place.map_or(Some(0), |place| self.begins.iter().find(|(own, _)| *own == place).map(|(_, page)| *page))?;
        let next = self.begins.iter().map(|(_, page)| *page).find(|page| *page > first);
        Some([first, next.unwrap_or(self.pages.count())])
    }

    /// Where `page` is.
    fn at(&self, page: usize) -> At {
        let own = self.begins.iter().rev().find(|(_, begin)| *begin <= page);
        own.map_or(At { test: None, page }, |(place, begin)| At { test: Some(*place), page: page - begin })
    }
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

/// Results between frames.
pub(crate) struct Export {
    which: Which,
    /// The tests of the earlier run that is shown, and those of them with no tick.
    as_ran: Option<(u64, AsRan)>,
    left_out: BTreeSet<usize>,
    unproven: Unproven,
    /// The same for an earlier run, of which nothing can run first.
    unproven_then: Unproven,
    graphs: bool,
    sign: bool,
    /// The folder with what ends it, and the name.
    path: String,
    /// A person gave it. Else it is offered, for this state of the drawing.
    is_given: bool,
    offered: Option<DrawingAt>,
    at: At,
    made: Option<Made>,
    /// The pages of a test that does not go in, while it is looked at.
    apart: Option<Made>,
    serial: u64,
    picture: Option<Picture>,
    /// The tests that run first are running.
    waits: bool,
    wrote: Option<Wrote>,
    /// The path that was looked at last, when, and since when a file is there.
    there: Option<(String, f64, Option<u64>)>,
    view: view::View,
}

impl Default for Export {
    fn default() -> Export {
        Export {
            which: Which::default(),
            as_ran: None,
            left_out: BTreeSet::new(),
            unproven: Unproven::default(),
            unproven_then: Unproven::AsTheyAre,
            graphs: true,
            sign: true,
            path: String::new(),
            is_given: false,
            offered: None,
            at: At::default(),
            made: None,
            apart: None,
            serial: 0,
            picture: None,
            waits: false,
            wrote: None,
            there: None,
            view: view::View::default(),
        }
    }
}

impl Export {
    /// Has it show the summary: the tests have other places.
    pub(in crate::simulation) fn show_summary(&mut self) {
        self.at = At::default();
    }

    /// Has it show the last run of each test.
    pub(super) fn show_last(&mut self) {
        self.show(Which::Last);
    }

    /// Whether the file is written once the tests that run first are over.
    pub(in crate::simulation) fn is_waiting(&self) -> bool {
        self.waits
    }

    /// The path that is offered is asked for again when Results is seen next.
    pub(super) fn forget_path(&mut self) {
        self.offered = None;
    }

    fn show(&mut self, which: Which) {
        if self.which != which {
            (self.which, self.as_ran, self.at, self.wrote) = (which, None, At::default(), None);
            self.left_out.clear();
        }
    }

    /// What is done with the tests that have no result that counts.
    fn unproven(&self) -> Unproven {
        match self.which {
            Which::Last => self.unproven,
            Which::Run(_) => self.unproven_then,
        }
    }

    /// How many go in, as they are ticked.
    fn ticked(&self) -> usize {
        self.made.as_ref().map_or(0, |made| made.of.rows.iter().filter(|row| row.is_ticked).count())
    }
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
    pub(super) fn tests_there(&self) -> impl Iterator<Item = usize> + '_ {
        let editor = &self.simulation.script;
        editor.tests.iter().enumerate().filter(|(_, t)| t.script != editor.none).map(|(i, _)| i)
    }

    /// The earlier run that is shown.
    pub(super) fn run_shown(&self) -> Option<&Arc<Ran>> {
        let Which::Run(when_ms) = self.simulation.manage.export.which else { return None };
        self.simulation.manage.results.runs.iter().find(|ran| ran.when_ms == when_ms)
    }

    /// The test of the project whose page is shown, or why there is none.
    pub(super) fn test_picked(&self) -> Result<usize, &'static str> {
        let Some(place) = self.simulation.manage.export.at.test else { return Err(tr!("simulation.results.pick_first")) };
        let Some(ran) = self.run_shown() else { return Ok(place) };
        self.test_called(name_in(ran, place)).ok_or(tr!("simulation.results.is_gone"))
    }

    /// The test of the project with this name.
    fn test_called(&self, name: &str) -> Option<usize> {
        self.tests_there().find(|i| self.simulation.script.tests.get(*i).is_some_and(|t| t.script.test == name))
    }

    /// Why the file cannot be written now.
    pub(super) fn export_off(&self) -> Option<&'static str> {
        if !self.results_shown() {
            // It leads there.
            return None;
        }
        let export = &self.simulation.manage.export;
        if self.simulation.script.at.is_some() {
            Some(tr!("simulation.script.is_running"))
        } else if self.simulation.manage.batch.is_some() {
            Some(tr!("simulation.tests.running_now"))
        } else if export.ticked() == 0 {
            Some(tr!("simulation.export.nothing_ticked"))
        } else if parted(&export.path).1.trim().is_empty() {
            Some(tr!("simulation.export.is_folder"))
        } else {
            None
        }
    }

    /// Offers a path, where a person gave none and the drawing is another than when it was offered.
    fn offer_path(&mut self) {
        let now = self.simulation.today.as_ref().map(|today| today.drawing.clone());
        let export = &self.simulation.manage.export;
        if export.is_given || (export.offered.is_some() && export.offered == now) {
            return;
        }
        let path = self.export_path();
        let export = &mut self.simulation.manage.export;
        (export.path, export.offered) = (path, now);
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

    /// The tests that Results shows, each as it stands.
    fn result_rows(&mut self) -> Vec<Row> {
        let Some(ran) = self.run_shown().cloned() else {
            // It is not kept any more.
            self.simulation.manage.export.show_last();
            return self.tests_there().filter_map(|place| self.last_row(place)).collect();
        };
        let of = |i: usize| ran.beside.get(i).and_then(|beside| beside.script());
        let export = &mut self.simulation.manage.export;
        if export.as_ran.as_ref().is_none_or(|(when_ms, _)| *when_ms != ran.when_ms) {
            export.as_ran = Some((ran.when_ms, (0..ran.came.tests().len()).map(of).collect()));
        }
        let now = self.tests_now();
        let row = |place: usize| {
            let script = self.script_then(&ran, place);
            let steps = script.map_or_else(|| ran.came.tests().get(place).map_or(0, |outcome| outcome.steps.len()), |script| script.steps.len());
            Row {
                place,
                name: name_in(&ran, place).to_string(),
                notes: script.and_then(|script| script.notes.clone()),
                steps,
                mark: ran.on.test(place).map(|on| on.test),
                stands: now.stood(&ran, place, steps),
                when_ms: Some(ran.when_ms),
                is_ticked: !self.simulation.manage.export.left_out.contains(&place),
            }
        };
        (0..ran.came.tests().len() + ran.came.not_run().len()).map(row).collect()
    }

    /// The test at `place` as its last run left it.
    fn last_row(&self, place: usize) -> Option<Row> {
        let test = self.simulation.script.tests.get(place)?;
        let ran = test.kept.ran.as_ref().and_then(|ran| self.simulation.manage.results.run_of(&test.script.test, ran));
        Some(Row {
            place,
            name: test.script.test.clone(),
            notes: test.script.notes.clone(),
            steps: test.script.steps.len(),
            mark: Some(test.mark),
            stands: self.stands(place),
            when_ms: ran.map(|(ran, _)| ran.when_ms),
            is_ticked: !test.is_left_out,
        })
    }

    /// The test at `place` of an earlier run: as it ran, else the one that is called so now.
    fn script_then(&self, ran: &Ran, place: usize) -> Option<&Script> {
        let as_ran = self.simulation.manage.export.as_ran.as_ref().and_then(|(_, all)| all.get(place)?.as_ref());
        as_ran.or_else(|| Some(&self.simulation.script.tests.get(self.test_called(name_in(ran, place))?)?.script))
    }

    /// What the pages are of now.
    fn export_of(&mut self, unproven: Unproven) -> Of {
        let settings = self.simulation_view().setup;
        let rows = self.result_rows();
        let drawing = self.simulation.today.as_ref().map(|today| today.drawing.clone());
        let export = &self.simulation.manage.export;
        Of { which: export.which, rows, settings, drawing, unproven, graphs: export.graphs, sign: export.sign }
    }

    /// Makes the pages again where something they show was changed. `unproven`: what is done with the tests that have no result.
    fn make_export(&mut self, unproven: Unproven) {
        let of = self.export_of(unproven);
        let export = &mut self.simulation.manage.export;
        if let Some(made) = &export.made {
            if made.of == of {
                return;
            }
            // What was written is not this any more. What is done with the rest is no difference: that has a click of its own.
            if (Of { unproven, ..made.of.clone() }) != of {
                export.wrote = None;
            }
        }
        if let Some(made) = self.made(of) {
            self.simulation.manage.export.made = Some(made);
        }
    }

    /// Makes the pages of the test that is looked at, where it does not go in.
    fn make_apart(&mut self) {
        let export = &self.simulation.manage.export;
        let (Some(made), Some(place)) = (&export.made, export.at.test) else { return };
        let is_there = made.of.rows.iter().any(|row| row.place == place);
        if !is_there {
            self.simulation.manage.export.show_summary();
            return;
        }
        if made.room_of(Some(place)).is_some() {
            self.simulation.manage.export.apart = None;
            return;
        }
        let rows = made.of.rows.iter().map(|row| Row { is_ticked: row.place == place, ..row.clone() }).collect();
        let of = Of { rows, unproven: Unproven::AsTheyAre, ..made.of.clone() };
        if export.apart.as_ref().is_none_or(|apart| apart.of != of) {
            let apart = self.made(of);
            self.simulation.manage.export.apart = apart;
        }
    }

    /// The pages of `of`. `None`: the project is busy.
    fn made(&mut self, of: Of) -> Option<Made> {
        let (project, reading) = (self.project.clone()?, self.drawn()?);
        let doc = project.read(&mut self.cad.session, |p, _| p.ledger.shared()).ok()?;
        // Read apart: a test can begin with another supply.
        let mut ground = Drawn::new(doc, of.settings.supply, &of.settings.kinds);
        let run = self.run_shown().cloned();
        let (mut tests, mut left_out, mut lacks) = (Vec::new(), Vec::new(), Vec::new());
        let mut places = Vec::new();
        for row in &of.rows {
            if !row.is_ticked {
                left_out.push(row.name.clone());
                continue;
            }
            // The test it is now, that can run.
            let own = if run.is_some() { self.test_called(&row.name) } else { Some(row.place) };
            let entry = own.and_then(|place| self.simulation.script.tests.get(place));
            let ran = match &run {
                Some(run) => Some((run.clone(), row.place)).filter(|(run, place)| run.came.tests().get(*place).is_some()),
                None => entry.and_then(|t| self.simulation.manage.results.run_of(&row.name, t.kept.ran.as_ref()?)),
            };
            // A result that is not kept any more proves nothing on paper.
            let is_kept = ran.is_some();
            let is_proven = is_proven(&row.stands) && is_kept;
            let cannot = match (entry, &run) {
                (Some(entry), None) if !is_proven => {
                    let has_twin = of.rows.iter().filter(|other| other.name == row.name).count() > 1;
                    cannot_run(&mut ground, &entry.script, has_twin, &of.settings)
                }
                (Some(_) | None, None | Some(_)) => Vec::new(),
            };
            let stands = match (&run, self.standing(&row.stands, &cannot, of.unproven)) {
                (Some(run), Standing::NotRun { .. }) => Standing::NotRun { why: why_then(run, row.place) },
                (None, Standing::Passed | Standing::Failed) if !is_kept && of.unproven == Unproven::RunFirst && cannot.is_empty() => {
                    Standing::RunsFirst
                }
                (_, stands) => stands,
            };
            if !is_proven {
                lacks.push(Lacks { can_run: cannot.is_empty() && entry.is_some(), ..lack(row, is_kept, &cannot) });
                if of.unproven == Unproven::LeaveOut {
                    left_out.push(row.name.clone());
                    continue;
                }
            }
            let then = run.as_ref().and_then(|run| self.script_then(run, row.place));
            let script = then.or(entry.map(|entry| &entry.script)).cloned().unwrap_or_else(crate::simulation::script::empty);
            places.push(row.place);
            tests.push(Entered::new(&Script { test: row.name.clone(), notes: row.notes.clone(), ..script }, stands, ran));
        }
        let made_ms = (crate::shell::host::host().now_ms)();
        let settings = run.as_ref().and_then(|run| began(&run.came)).unwrap_or_else(|| of.settings.clone());
        let report = Report { tests, ran_ms: run.map(|run| run.when_ms), left_out, settings, made_ms, graphs: of.graphs, sign: of.sign };
        let pages = project.read(&mut self.cad.session, |p, _| p.report_pages(&report, &reading.drawn)).ok()?;
        let begins = places.into_iter().zip(pages.begins().iter().copied()).collect();
        let export = &mut self.simulation.manage.export;
        export.serial += 1;
        Some(Made { of, pages, lacks, begins, serial: export.serial })
    }

    /// Goes back to the last run of each test of the earlier run that is shown, with the same ticks, to run those that have no result.
    fn run_first_instead(&mut self) {
        let Some(made) = &self.simulation.manage.export.made else { return };
        let ticked: BTreeSet<String> = made.of.rows.iter().filter(|row| row.is_ticked).map(|row| row.name.clone()).collect();
        for test in &mut self.simulation.script.tests {
            test.is_left_out = !ticked.contains(&test.script.test);
        }
        let export = &mut self.simulation.manage.export;
        export.show_last();
        export.unproven = Unproven::RunFirst;
    }

    /// What the export does in a frame before it is shown: where the tests that ran first are over, the file is written; stopped, it is not.
    pub(super) fn export_goes_on(&mut self, is_over: bool) {
        let is_stopped = self.simulation.manage.batch.is_none();
        let export = &mut self.simulation.manage.export;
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
        self.read_today();
        self.offer_path();
        self.make_export(self.simulation.manage.export.unproven());
        let export = &mut self.simulation.manage.export;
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
        let first: Vec<usize> = match (&export.made, export.unproven()) {
            (Some(made), Unproven::RunFirst) => made.lacks.iter().filter(|lack| lack.can_run).map(|lack| lack.place).collect(),
            (Some(_) | None, _) => Vec::new(),
        };
        if first.is_empty() {
            let unproven = if export.unproven() == Unproven::RunFirst { Unproven::AsTheyAre } else { export.unproven() };
            self.write_export(unproven);
            return;
        }
        let tests: Vec<Script> = first.iter().filter_map(|i| self.simulation.script.tests.get(*i)).map(|t| t.script.clone()).collect();
        let is_begun = self.run_tests_apart(&tests);
        self.simulation.manage.export.waits = is_begun;
    }

    /// Makes the pages as they go into the file, and writes it.
    fn write_export(&mut self, unproven: Unproven) {
        // As of this moment.
        self.simulation.manage.export.made = None;
        self.read_today();
        self.make_export(unproven);
        let export = &mut self.simulation.manage.export;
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
        let export = &mut self.simulation.manage.export;
        (export.path, export.is_given, export.wrote, export.there) = (path, true, None, None);
    }

    /// The path the export has, to begin the system's dialog with.
    pub(crate) fn export_at(&self) -> Option<PathBuf> {
        let path = self.simulation.manage.export.path.trim();
        (!path.is_empty()).then(|| PathBuf::from(path))
    }
}

/// The name of the test at `place` of `ran`, those that could not run after those that did.
fn name_in(ran: &Ran, place: usize) -> &str {
    let (all, not_run) = (ran.came.tests(), ran.came.not_run());
    all.iter().map(|test| test.test.as_str()).chain(not_run.iter().map(|test| test.test.as_str())).nth(place).unwrap_or_default()
}

/// Why the test at `place` of `ran` did not run then.
fn why_then(ran: &Ran, place: usize) -> Vec<Sentence> {
    let Some(of) = place.checked_sub(ran.came.tests().len()).and_then(|i| ran.came.not_run().get(i)) else { return Vec::new() };
    // One that was read from a file has its words alone.
    let own = |(i, why): (usize, &String)| {
        of.said.get(i).and_then(|said| said.sentence()).cloned().unwrap_or_else(|| Sentence::subject(Fill::own(why.as_str())))
    };
    of.why.iter().enumerate().map(own).collect()
}

/// How the circuit began in that run.
fn began(came: &Came) -> Option<Setup> {
    match came {
        Came::One(outcome) => outcome.setup.clone(),
        Came::Set(set) => Some(set.setup.clone()),
    }
}

/// Why the test of `row` has no result that counts, in the language shown.
fn lack(row: &Row, is_kept: bool, cannot: &[Sentence]) -> Lacks {
    let not_run = match (&row.stands, row.when_ms) {
        // Of an earlier run.
        (Stands::NotRun { why: Some(why) }, Some(_)) => format!("{}: {why}", tr!("simulation.script.not_run")),
        _ => tr!("simulation.script.not_run").to_string(),
    };
    let (mut why, mark) = match &row.stands {
        Stands::Outdated { since, .. } => {
            let mark = match since {
                Since::Drawing => tr!("printed.simulation.old_drawing"),
                Since::Test => tr!("printed.simulation.old_test"),
                Since::Settings => tr!("printed.simulation.old_settings"),
            };
            (crate::text::said(&since.sentence()), mark)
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
