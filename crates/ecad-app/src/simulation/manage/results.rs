//! **Results**: every run of a test or of several, what was found, and what is different from an earlier one.
//!
//! # Semantics
//! - A run is kept when it is over, on the page or without it. One that was stopped is none.
//! - The last ones are kept for the project in a file on this computer ([`ecad_engine::simulation::results`]), written off the frame.
//! - Each says which revision it is of, and whether the drawing was changed since.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ecad_electrical::circuits::simulation::script::{Outcome, StepResult, compare};
use ecad_engine::simulation::results::{Came, DrawingAt, MOST_RESULTS, News, Ran, Store};
use ecad_text_macros::{en, tr};
use ecad_widgets::control::Select;
use ecad_widgets::prim::{self, Button, Tone};
use ecad_widgets::table::{Cell, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Rect, pos2};

use super::tests_part::{framed, named, passed};
use super::{plain_table, renew};
use crate::shell::app::App;
use crate::shell::home::when_words;
use crate::shell::pick::PickFor;
use crate::simulation::script::Kept;
use crate::simulation::words;

/// The folder of the results in the program's settings folder.
const FOLDER: &str = "simulation-results";
/// How long the program waits for the last one as it ends.
const LAST: Duration = Duration::from_secs(2);
/// How soon it looks again for results that are being read.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

const WHEN: ColumnId = ColumnId(0);
const WHAT: ColumnId = ColumnId(1);
const WENT: ColumnId = ColumnId(2);
const REVISION: ColumnId = ColumnId(3);
const SINCE: ColumnId = ColumnId(4);

const TEST: ColumnId = ColumnId(0);
const NUMBER: ColumnId = ColumnId(1);
const STEP: ColumnId = ColumnId(2);
const AT: ColumnId = ColumnId(3);
const FOUND: ColumnId = ColumnId(4);
const NOTE: ColumnId = ColumnId(5);

/// The part of the room the runs have, and the field an earlier one is picked in.
const RUNS_PART: f32 = 0.42;
const EARLIER_W: f32 = 300.0;

/// The runs, the newest first.
#[derive(Default)]
struct Runs {
    cols: Vec<Column>,
    keys: Vec<u64>,
    rows: Vec<Arc<Ran>>,
    /// The drawing as it is now.
    now: Option<DrawingAt>,
}

/// What was run, in words.
fn what(ran: &Ran) -> String {
    match ran.came.tests() {
        [one] => named(&one.test).to_string(),
        all => tr!("simulation.results.n_tests", n = all.len()),
    }
}

impl TableSource for Runs {
    type Key = u64;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[u64] {
        &self.keys
    }

    fn cell(&self, key: u64, col: ColumnId) -> Cell {
        let Some(at) = self.rows.iter().find(|r| r.when_ms == key) else { return Cell::Empty };
        match col {
            WHEN => Cell::Text(when_words(at.when_ms)),
            WHAT => Cell::Text(what(at)),
            WENT => {
                let all = at.came.tests();
                let failed = all.iter().filter(|t| !t.passed).count();
                if failed == 0 || all.len() == 1 {
                    passed(failed == 0)
                } else {
                    Cell::Badge(tr!("simulation.results.n_failed", n = failed, of = all.len()), Tone::Error)
                }
            }
            REVISION => Cell::read(at.revision.clone()),
            SINCE if self.now.as_ref() == Some(&at.drawing) => Cell::read(tr!("simulation.results.unchanged")),
            SINCE => Cell::Badge(tr!("simulation.results.changed").into(), Tone::Warning),
            _ => Cell::Empty,
        }
    }
}

/// A line of what came of a run, or of what is different.
#[derive(Debug, Clone, Default, PartialEq)]
struct Line {
    test: String,
    number: String,
    step: String,
    at: String,
    found: Option<(Tone, String)>,
    note: String,
}

/// Lines under one another.
struct Lines {
    cols: Vec<Column>,
    keys: Vec<usize>,
    rows: Vec<Line>,
}

impl TableSource for Lines {
    type Key = usize;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[usize] {
        &self.keys
    }

    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        let Some(at) = self.rows.get(key) else { return Cell::Empty };
        match col {
            TEST => Cell::Text(at.test.clone()),
            NUMBER => Cell::read(at.number.clone()),
            STEP => Cell::Text(at.step.clone()),
            AT => Cell::read(at.at.clone()),
            FOUND => at.found.clone().map_or(Cell::Empty, |(tone, words)| Cell::Badge(words, tone)),
            NOTE => Cell::read(at.note.clone()),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        let at = self.rows.get(key)?;
        match col {
            FOUND => at.found.as_ref().map(|(_, words)| words.clone()),
            STEP => Some(at.step.clone()),
            NOTE => Some(at.note.clone()).filter(|n| !n.is_empty()),
            _ => None,
        }
    }
}

/// Results between frames.
pub(crate) struct Results {
    /// The project they are of.
    of: Option<String>,
    runs: Runs,
    table: Table<u64>,
    lines: Lines,
    lines_table: Table<usize>,
    /// The run whose lines are shown, and the earlier one it is compared with.
    shown: Option<(u64, Option<u64>)>,
    /// The earlier run picked.
    earlier: Option<u64>,
    /// `None` until something is read or kept, then the store if this computer has a folder for it.
    store: Option<Option<Store>>,
    /// They are being read.
    is_reading: bool,
    /// Why they were not written.
    failed: Option<String>,
}

impl Default for Results {
    fn default() -> Results {
        let runs = vec![
            Column::read(WHEN.0, en!("simulation.results.when"), Width::Initial(130.0)).unsorted(),
            Column::read(WHAT.0, en!("simulation.script.name"), Width::Initial(190.0)).unsorted(),
            Column::read(WENT.0, en!("simulation.script.result"), Width::Initial(110.0)).unsorted(),
            Column::read(REVISION.0, en!("publish.revision"), Width::Initial(80.0)).unsorted(),
            Column::read(SINCE.0, en!("simulation.results.since"), Width::Remainder).unsorted(),
        ];
        let lines = vec![
            Column::read(TEST.0, en!("simulation.script.name"), Width::Initial(180.0)).unsorted(),
            Column::read(NUMBER.0, "", Width::Fixed(38.0)).unsorted(),
            Column::read(STEP.0, en!("simulation.ribbon.step"), Width::Initial(270.0)).unsorted(),
            Column::read(AT.0, en!("devices.renumber_dialog.at"), Width::Initial(70.0)).unsorted(),
            Column::read(FOUND.0, en!("simulation.steps.went"), Width::Initial(290.0)).unsorted(),
            Column::read(NOTE.0, en!("simulation.script.note"), Width::Remainder).unsorted(),
        ];
        Results {
            of: None,
            runs: Runs { cols: runs, ..Runs::default() },
            table: plain_table("ecad.simulation.results", "results", en!("simulation.results.none")),
            lines: Lines { cols: lines, keys: Vec::new(), rows: Vec::new() },
            lines_table: plain_table("ecad.simulation.results.lines", "lines", en!("simulation.results.no_difference")),
            shown: None,
            earlier: None,
            store: None,
            is_reading: false,
            failed: None,
        }
    }
}

impl Results {
    /// The run that is picked.
    pub(crate) fn picked(&self) -> Option<&Arc<Ran>> {
        let key = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        self.runs.rows.iter().find(|r| r.when_ms == key)
    }

    fn set(&mut self, rows: Vec<Arc<Ran>>) {
        self.runs.keys = rows.iter().map(|r| r.when_ms).collect();
        self.runs.rows = rows;
        renew(&mut self.table, &self.runs);
        self.shown = None;
    }

    /// Has the lines of the run that is picked, or what is different from the earlier one.
    fn read_lines(&mut self) {
        let Some(ran) = self.picked().cloned() else { return };
        let earlier = self.earlier.and_then(|at| self.runs.rows.iter().find(|r| r.when_ms == at)).cloned();
        let key = (ran.when_ms, earlier.as_ref().map(|r| r.when_ms));
        if self.shown == Some(key) {
            return;
        }
        self.lines.rows = earlier.map_or_else(|| all_lines(&ran.came), |earlier| differences(&earlier.came, &ran.came));
        self.lines.keys = (0..self.lines.rows.len()).collect();
        renew(&mut self.lines_table, &self.lines);
        self.shown = Some(key);
    }
}

/// What was found at a step.
fn found(s: &StepResult) -> String {
    s.found.as_ref().map(|found| words::told(&s.found_said, found)).unwrap_or_default()
}

/// Every step of every test of a run, and under each test what else went wrong.
fn all_lines(came: &Came) -> Vec<Line> {
    let mut out = Vec::new();
    for test in came.tests() {
        let name = named(&test.test).to_string();
        out.extend(test.steps.iter().enumerate().map(|(i, s)| Line {
            // The name stands at the first of its steps.
            test: if i == 0 { name.clone() } else { String::new() },
            number: (i + 1).to_string(),
            step: words::told(&s.step_said, &s.step),
            at: s.at_ms.map(words::time).unwrap_or_default(),
            found: match s.ok {
                Some(true) => Some((Tone::Ok, tr!("simulation.script.ok").to_string())),
                Some(false) => Some((Tone::Error, found(s))),
                None => Some((Tone::Neutral, tr!("simulation.script.not_run").to_string())),
            },
            note: s.note.clone().unwrap_or_default(),
        }));
        out.extend(test.notices.iter().map(|told| Line {
            step: tr!("simulation.script.notices").to_string(),
            at: words::time(told.at_ms),
            found: Some((Tone::Warning, format!("{}  {}", told.about, words::told(&told.said, &told.what)))),
            ..Line::default()
        }));
    }
    out
}

/// What is different in `now` from `before`, a line a test.
fn differences(before: &Came, now: &Came) -> Vec<Line> {
    let compared = compare(before.tests(), now.tests());
    let failing = |test: &str| {
        let of: Option<&Outcome> = now.tests().iter().find(|t| t.test == test);
        let place = of.and_then(|t| t.steps.iter().position(|s| s.ok == Some(false)));
        of.zip(place).and_then(|(t, i)| Some((i, t.steps.get(i)?.clone())))
    };
    let line = |test: &String, words: &str, tone: Tone| {
        let at = failing(test);
        Line {
            test: named(test).to_string(),
            number: at.as_ref().map(|(i, _)| (i + 1).to_string()).unwrap_or_default(),
            step: at.as_ref().map(|(_, s)| words::told(&s.step_said, &s.step)).unwrap_or_default(),
            at: at.as_ref().and_then(|(_, s)| s.at_ms).map(words::time).unwrap_or_default(),
            found: Some((tone, words.to_string())),
            note: at.map(|(_, s)| found(&s)).unwrap_or_default(),
        }
    };
    let mut out: Vec<Line> = compared.now_fail.iter().map(|t| line(t, tr!("simulation.results.now_fails"), Tone::Error)).collect();
    out.extend(compared.still_fail.iter().map(|t| {
        let words = if t.elsewhere { tr!("simulation.results.elsewhere") } else { tr!("simulation.results.still_fails") };
        line(&t.test, words, Tone::Error)
    }));
    out.extend(compared.now_pass.iter().map(|t| line(t, tr!("simulation.results.now_passes"), Tone::Ok)));
    out.extend(compared.new.iter().map(|t| line(t, tr!("simulation.results.new"), Tone::Neutral)));
    out.extend(compared.gone.iter().map(|t| line(t, tr!("simulation.results.gone"), Tone::Warning)));
    out
}

impl App {
    /// The store of the results. `None` on a computer with no folder for them.
    fn result_store(&mut self) -> Option<&Store> {
        let store = self.simulation.manage.results.store.get_or_insert_with(|| {
            let host = crate::shell::host::host();
            let folder: PathBuf = host.settings.dir()?.join(FOLDER);
            Store::new(folder, host.keep_private)
        });
        store.as_ref()
    }

    /// Asks for the results of the project shown, where another was before.
    pub(in crate::simulation) fn read_results(&mut self) {
        let key = self.project_key();
        if self.simulation.manage.results.of == key {
            return;
        }
        let results = &mut self.simulation.manage.results;
        (results.of, results.earlier, results.failed, results.is_reading) = (key.clone(), None, None, false);
        results.set(Vec::new());
        if let Some(key) = key
            && let Some(store) = self.result_store()
        {
            store.read(&key);
            self.simulation.manage.results.is_reading = true;
        }
    }

    /// Takes what the store has to say.
    pub(super) fn take_results(&mut self, ctx: &egui::Context) {
        let news = self.simulation.manage.results.store.as_ref().and_then(Option::as_ref).map(Store::take).unwrap_or_default();
        let results = &mut self.simulation.manage.results;
        for one in news {
            match one {
                News::Read(project, read) if Some(&project) == results.of.as_ref() => {
                    results.is_reading = false;
                    // What was run meanwhile is newer.
                    let mut all = results.runs.rows.clone();
                    let is_new = !all.is_empty();
                    all.extend(read.into_iter().map(Arc::new));
                    all.truncate(MOST_RESULTS);
                    results.set(all.clone());
                    if is_new && let Some(Some(store)) = &results.store {
                        store.write(&project, all);
                    }
                }
                News::NotWritten(project, why) if Some(&project) == results.of.as_ref() => results.failed = Some(why),
                // Of another project.
                News::Read(..) | News::NotWritten(..) => {}
            }
        }
        if results.is_reading {
            ctx.request_repaint_after(LOOK_AGAIN);
        }
    }

    /// Waits for the last result to be written, as the program ends.
    pub(crate) fn settle_results(&self) {
        if let Some(Some(store)) = &self.simulation.manage.results.store {
            store.settle(LAST);
        }
    }

    /// The drawing and its revision now.
    fn drawing_now(&mut self) -> Option<(DrawingAt, String)> {
        self.project.clone()?.read(&mut self.cad.session, |p, _| (p.drawing_at(), p.revision_shown())).ok()
    }

    /// Keeps what came of a run that is over, and says at each test how it went.
    pub(super) fn note_result(&mut self, came: Came) {
        let Some((drawing, revision)) = self.drawing_now() else { return };
        let editor = &mut self.simulation.script;
        for outcome in came.tests() {
            for test in editor.tests.iter_mut().filter(|t| t.script.test == outcome.test) {
                test.kept.passed = Some(outcome.passed);
                // Each of its steps shows what was found, unless it was changed while it ran.
                let is_of_it = outcome.steps.len() == test.script.steps.len() * test.script.repeat as usize;
                test.outcome = is_of_it.then(|| Arc::new(outcome.clone()));
            }
        }
        if editor.at.is_none() {
            editor.outcome = editor.tests.get(editor.open).and_then(|t| t.outcome.clone()).or(editor.outcome.take());
        }
        self.keep_tests();
        let now = (crate::shell::host::host().now_ms)();
        let results = &mut self.simulation.manage.results;
        // Each has a time of its own.
        let when_ms = results.runs.rows.first().map_or(now, |last| now.max(last.when_ms + 1));
        let mut all = vec![Arc::new(Ran { when_ms, revision, drawing, came })];
        all.extend(results.runs.rows.iter().cloned());
        all.truncate(MOST_RESULTS);
        results.set(all.clone());
        results.table.selection.set([when_ms]);
        results.earlier = None;
        let (of, is_reading) = (results.of.clone(), results.is_reading);
        // Those that are being read are written with it.
        if let Some(of) = of.filter(|_| !is_reading)
            && let Some(store) = self.result_store()
        {
            store.write(&of, all);
        }
    }

    /// Keeps what came of the test that was over on the page just now.
    pub(in crate::simulation) fn note_page_test(&mut self) {
        let Some(outcome) = self.simulation.script.outcome.clone() else { return };
        // One that a person stopped came to nothing.
        if outcome.passed || outcome.steps.iter().any(|s| s.ok == Some(false)) {
            self.note_result(Came::One(outcome.as_ref().clone()));
        }
    }

    pub(super) fn results_part(&mut self, ui: &mut egui::Ui) {
        let now = self.drawing_now().map(|(at, _)| at);
        let results = &mut self.simulation.manage.results;
        if results.runs.now != now {
            results.runs.now = now;
            renew(&mut results.table, &results.runs);
        }
        if results.picked().is_none()
            && let Some(first) = results.runs.keys.first()
        {
            results.table.selection.set([*first]);
        }
        let room = ui.available_rect_before_wrap();
        let split = room.top() + room.height() * RUNS_PART;
        let upper = Rect::from_min_max(room.min, pos2(room.right(), split));
        let lower = Rect::from_min_max(pos2(room.left(), split + space::M), room.max);
        framed(ui, upper, "ecad.simulation.results.runs", |ui| {
            let results = &mut self.simulation.manage.results;
            if let Some(why) = &results.failed {
                prim::note(ui, &tr!("simulation.results.not_kept", why = why.clone()), Tone::Error);
            }
            for event in results.table.show(ui, &results.runs) {
                match event {
                    TableEvent::Selected(_) => results.earlier = None,
                    TableEvent::Export(what) => crate::workspace::export(ui, what),
                    TableEvent::GoTo { .. } | TableEvent::Open(_) | TableEvent::Commit { .. } | TableEvent::Button { .. } => {}
                }
            }
        });
        framed(ui, lower, "ecad.simulation.results.one", |ui| self.one_result(ui));
    }

    /// The run that is picked: its steps, or what is different from an earlier one.
    fn one_result(&mut self, ui: &mut egui::Ui) {
        let no_dialog = self.typed_paths().then(|| tr!("simulation.script.no_dialog"));
        let results = &mut self.simulation.manage.results;
        let Some(ran) = results.picked().cloned() else {
            prim::body(ui, tr!("simulation.results.none_how"), true);
            return;
        };
        let earlier: Vec<(u64, String)> = results
            .runs
            .rows
            .iter()
            .filter(|r| r.when_ms < ran.when_ms)
            .map(|r| (r.when_ms, format!("{}  {}", when_words(r.when_ms), what(r))))
            .collect();
        let mut save = false;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::M;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = Button::new(tr!("simulation.script.save_result")).small();
                save = ui.add(if let Some(why) = no_dialog { button.disabled(why) } else { button }).clicked();
                let none = tr!("simulation.results.no_earlier");
                let names: Vec<&str> = std::iter::once(none).chain(earlier.iter().map(|(_, name)| name.as_str())).collect();
                let mut at = results.earlier.and_then(|e| earlier.iter().position(|(when, _)| *when == e)).map_or(0, |i| i + 1);
                let was = at;
                let words = tr!("simulation.results.compare_with");
                ui.add_enabled_ui(!earlier.is_empty(), |ui| {
                    Select::new(&mut at, &names, words).author_id("ecad.simulation.results.earlier").width(EARLIER_W).show(ui);
                });
                if at != was {
                    results.earlier = at.checked_sub(1).and_then(|i| earlier.get(i)).map(|(when, _)| *when);
                }
                prim::body(ui, words, true);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let title = format!("{}, {}", what(&ran), when_words(ran.when_ms));
                    prim::heading(ui, &title);
                });
            });
        });
        results.read_lines();
        ui.add_space(space::S);
        results.lines_table.show(ui, &results.lines);
        if save {
            self.choose_file(PickFor::SaveTest(Kept::Ran));
        }
    }
}
