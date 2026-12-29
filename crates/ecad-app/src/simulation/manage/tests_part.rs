//! **Tests**: every test of the project, and the one that is open as a table of its steps, with the setup it has of its own.
//!
//! # Semantics
//! - It is the same test as in the section Script of Live ([`crate::simulation::script::Editor`]).
//! - A test is run without the page. How it went last is said until its steps are changed.

use std::sync::Arc;

use ecad_electrical::circuits::simulation::script::{Outcome, Script};
use ecad_text_macros::{en, tr};
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, Button, Tone};
use ecad_widgets::table::{Align, Cell, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Rect, pos2, vec2};

use super::form::{Form, summary};
use super::step_table::{StepTable, Went};
use super::{Reading, plain_table, renew};
use crate::shell::app::App;
use crate::simulation::words;
use crate::workspace::panels::Stack;

const NAME: ColumnId = ColumnId(0);
const STEPS: ColumnId = ColumnId(1);
const LAST: ColumnId = ColumnId(2);
const FILE: ColumnId = ColumnId(3);
/// The width of the list, at most and as a part of the room.
const LIST_W: f32 = 430.0;
const LIST_PART: f32 = 0.34;
/// The width of the field a test's name is typed in.
const NAME_W: f32 = 340.0;

#[derive(Debug, Clone, PartialEq)]
struct Row {
    name: String,
    steps: usize,
    passed: Option<bool>,
    saved: bool,
}

/// The list of the tests.
#[derive(Default)]
struct List {
    cols: Vec<Column>,
    keys: Vec<usize>,
    rows: Vec<Row>,
}

impl TableSource for List {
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
            NAME => Cell::Text(named(&at.name).to_string()),
            STEPS => Cell::Number(at.steps as f64, ""),
            LAST => at.passed.map_or(Cell::Empty, passed),
            FILE if !at.saved && at.steps > 0 => Cell::read(tr!("library.browser.not_saved")),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, _key: usize, col: ColumnId) -> Option<String> {
        (col == FILE).then(|| tr!("simulation.tests.not_saved").to_string())
    }
}

/// The name of a test, or that it has none.
pub(in crate::simulation) fn named(name: &str) -> &str {
    if name.trim().is_empty() { tr!("simulation.tests.unnamed") } else { name }
}

/// How it went, in a small label.
pub(super) fn passed(is: bool) -> Cell {
    if is { Cell::Badge(tr!("simulation.results.passed").into(), Tone::Ok) } else { Cell::Badge(tr!("simulation.script.not_ok").into(), Tone::Error) }
}

/// Tests between frames.
pub(crate) struct Tests {
    list: List,
    table: Table<usize>,
    steps: StepTable,
    form: Form,
    /// The setup of the test is shown in place of its steps.
    is_setup: bool,
}

impl Default for Tests {
    fn default() -> Tests {
        let cols = vec![
            Column::read(NAME.0, en!("simulation.script.name"), Width::Initial(185.0)).unsorted(),
            Column::read(STEPS.0, en!("simulation.script.steps"), Width::Initial(60.0)).unsorted().align(Align::Right),
            Column::read(LAST.0, en!("simulation.tests.last"), Width::Initial(70.0)).unsorted(),
            Column::read(FILE.0, en!("developer.debugger.file"), Width::Remainder).unsorted(),
        ];
        Tests {
            list: List { cols, ..List::default() },
            table: plain_table("ecad.simulation.tests", "tests", ""),
            steps: StepTable::of_test(),
            form: Form::new(["ecad.simulation.test.start", "ecad.simulation.test.sensors", "ecad.simulation.test.figures"], true),
            is_setup: false,
        }
    }
}

/// A frame in `rect`, with `add` in it.
pub(super) fn framed(ui: &mut egui::Ui, rect: Rect, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    crate::shell::in_rect(ui, rect, id, |ui| {
        let inside = Stack::inside(ui);
        let high = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
        Stack::frame().show(ui, |ui| {
            ui.set_width(inside);
            ui.set_min_height(high);
            ui.set_max_height(high);
            add(ui);
        });
    });
}

/// How each step of a test went, in the last round it did.
fn went(outcome: Option<&Arc<Outcome>>, steps: usize) -> Vec<Went> {
    let Some(outcome) = outcome.filter(|_| steps > 0) else { return Vec::new() };
    let done = outcome.steps.iter().take_while(|s| s.ok.is_some()).count();
    let round = done.saturating_sub(1) / steps * steps;
    let one = |s: &ecad_electrical::circuits::simulation::script::StepResult| {
        let ok = s.ok?;
        let at = s.at_ms.map(words::time).unwrap_or_default();
        Some((
            ok,
            if ok {
                tr!("simulation.steps.done_at", time = at)
            } else {
                s.found.as_ref().map(|found| words::told(&s.found_said, found)).unwrap_or_default()
            },
        ))
    };
    outcome.steps.iter().skip(round).take(steps).map(one).collect()
}

impl App {
    pub(super) fn tests_part(&mut self, ui: &mut egui::Ui, reading: &Arc<Reading>) {
        let room = ui.available_rect_before_wrap();
        let split = room.left() + (room.width() * LIST_PART).min(LIST_W);
        let left = Rect::from_min_max(room.min, pos2(split, room.bottom()));
        let right = Rect::from_min_max(pos2(split + space::M, room.top()), room.max);
        framed(ui, left, "ecad.simulation.tests.list", |ui| self.tests_list(ui));
        framed(ui, right, "ecad.simulation.tests.open", |ui| self.open_test_part(ui, reading));
    }

    fn tests_list(&mut self, ui: &mut egui::Ui) {
        let editor = &self.simulation.script;
        let row = |t: &crate::simulation::script::Entry| Row {
            name: t.script.test.clone(),
            steps: t.script.steps.len(),
            passed: t.kept.passed,
            saved: t.kept.saved,
        };
        let rows: Vec<Row> = editor.tests.iter().map(row).collect();
        let open = editor.open;
        let tests = &mut self.simulation.manage.tests;
        if tests.list.rows != rows || !tests.table.built() {
            tests.list.keys = (0..rows.len()).collect();
            tests.list.rows = rows;
            renew(&mut tests.table, &tests.list);
        }
        tests.table.reveal(&[open]);
        for event in tests.table.show(ui, &tests.list) {
            match event {
                TableEvent::Selected(keys) => {
                    if let Some(place) = keys.last().copied().filter(|place| *place != open) {
                        self.show_test(place);
                        self.simulation.manage.tests.is_setup = false;
                        return;
                    }
                }
                TableEvent::GoTo { .. } | TableEvent::Open(_) | TableEvent::Commit { .. } | TableEvent::Button { .. } => {}
                TableEvent::Export(what) => crate::workspace::export(ui, what),
            }
        }
    }

    /// The test that is open: its name and note, its setup in a line, and its steps.
    fn open_test_part(&mut self, ui: &mut egui::Ui, reading: &Arc<Reading>) {
        let editor = &self.simulation.script;
        let script = editor.script().clone();
        let is_testing = editor.at.is_some();
        let mut set: Option<Script> = None;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::M;
            let mut name = script.test.clone();
            let words = tr!("simulation.script.name");
            let is_twice = editor.tests.iter().filter(|t| t.script.test == script.test).count() > 1;
            let twice = is_twice.then(|| tr!("simulation.tests.twice"));
            let field = TextEntry::new(&mut name, words).placeholder(words).author_id("ecad.simulation.tests.name").bold(true).width(NAME_W);
            if field.read_only(is_testing).invalid(twice).show(ui).changed() {
                set = Some(Script { test: name, ..script.clone() });
            }
            ui.add_space(space::M);
            let mut note = script.notes.clone().unwrap_or_default();
            let words = tr!("simulation.script.note");
            let field = TextEntry::new(&mut note, words).placeholder(words).author_id("ecad.simulation.tests.note").width(ui.available_width());
            if field.read_only(is_testing).show(ui).changed() {
                set = Some(Script { notes: Some(note).filter(|n| !n.trim().is_empty()), ..script.clone() });
            }
        });
        ui.add_space(space::S);
        let mut is_setup = self.simulation.manage.tests.is_setup;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let words = if is_setup { tr!("simulation.tests.to_steps") } else { tr!("simulation.tests.change_setup") };
                if ui.add(Button::new(words).small()).clicked() {
                    is_setup = !is_setup;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    prim::body(ui, tr!("simulation.tests.setup"), true);
                    let own = summary(&script.setup).unwrap_or_else(|| tr!("simulation.tests.as_settings").to_string());
                    ui.add(egui::Label::new(own.as_str()).truncate()).on_hover_text(own.as_str());
                });
            });
        });
        self.simulation.manage.tests.is_setup = is_setup;
        ui.add_space(space::S);
        let changed = if is_setup { self.setup_of_test(ui, &script, reading) } else { self.steps_of_test(ui, &script, reading, !is_testing) };
        if let Some(script) = changed.or(set) {
            self.set_script(script);
        }
    }

    fn steps_of_test(&mut self, ui: &mut egui::Ui, script: &Script, reading: &Arc<Reading>, can_change: bool) -> Option<Script> {
        let editor = &self.simulation.script;
        let of_step = |i: usize| editor.wrong.iter().find(|w| w.step == Some(i)).map(|w| w.why.clone());
        let wrong: Vec<Option<String>> = (0..script.steps.len()).map(of_step).collect();
        let whole: Vec<String> = editor.wrong.iter().filter(|w| w.step.is_none()).map(|w| w.why.clone()).collect();
        let went = went(editor.outcome.as_ref(), script.steps.len());
        let steps = &mut self.simulation.manage.tests.steps;
        steps.set(&script.steps, wrong, went, reading, can_change);
        for why in &whole {
            prim::note(ui, why, Tone::Error);
        }
        // What adds a step keeps its room under the table.
        let foot = 3.0 * size::CONTROL + 3.0 * space::S;
        let high = (ui.available_height() - foot).max(4.0 * size::ROW_TABLE);
        let mut changed = None;
        ui.allocate_ui(vec2(ui.available_width(), high), |ui| {
            ui.set_min_height(high);
            changed = steps.show(ui, false);
        });
        ui.add_space(space::S);
        if can_change {
            changed = steps.tools(ui).or(changed);
        }
        changed.map(|steps| Script { steps, ..script.clone() })
    }

    /// The setup a test has of its own, in the form of the settings.
    fn setup_of_test(&mut self, ui: &mut egui::Ui, script: &Script, reading: &Arc<Reading>) -> Option<Script> {
        let mut set = None;
        let form = &mut self.simulation.manage.tests.form;
        form.set(&script.setup, reading);
        let room = ui.available_rect_before_wrap();
        crate::inspector::in_scroll(ui, room, "ecad.simulation.test.setup", |ui| {
            ui.set_width(ui.available_width() - space::M);
            prim::note(ui, tr!("simulation.tests.setup_how"), Tone::Neutral);
            ui.add_space(space::S);
            prim::property_row(ui, tr!("simulation.settings.supply"), |ui| set = form.supply(ui, "ecad.simulation.test.supply"));
            if let Some(why) = form.supply_refused() {
                prim::note(ui, why, Tone::Error);
            }
            ui.add_space(space::M);
            prim::heading(ui, tr!("simulation.settings.start"));
            set = form.start(ui).or(set.take());
            ui.add_space(space::M);
            prim::heading(ui, tr!("simulation.settings.sensors"));
            set = form.sensors(ui).or(set.take());
            ui.add_space(space::M);
            prim::heading(ui, tr!("simulation.settings.figures"));
            set = form.figures(ui).or(set.take());
        });
        set.map(|setup| Script { setup, ..script.clone() })
    }
}
