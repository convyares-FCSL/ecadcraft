//! **Tests**: every test of the project at the left, the steps of the one that is open in the middle, and every block to add one from at the right.
//!
//! # Semantics
//! - It is the same test as in the section Script of Live ([`crate::simulation::script::Editor`]), and the same list of steps
//!   ([`App::step_list`]), wide. It has no bound here.
//! - The blocks stand open until a person closes them; **Add step** brings them back.
//! - A right-click on a test runs, copies or deletes that one, as the ribbon does with the one that is open.
//! - A test is run without the page. The list says of each how it stands ([`crate::simulation::stands`]).
//! - Where there is no room for three, the steps take their narrow form.

use std::sync::Arc;

use ecad_simulation::script::Script;
use ecad_text_macros::{en, tr};
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, Button, Tone};
use ecad_widgets::table::{Align, Cell, Column, ColumnId, Holds, MenuItem, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use super::form::{Form, summary};
use super::{Reading, plain_table, renew};
use crate::commands::ribbon::{Run, ShellRun, SimulationRun};
use crate::shell::app::App;
use crate::simulation::in_project::Stored;
use crate::simulation::pickers::Beside;
use crate::simulation::stands::Stands;
use crate::workspace::panels::Stack;

const NAME: ColumnId = ColumnId(0);
const STEPS: ColumnId = ColumnId(1);
const LAST: ColumnId = ColumnId(2);
const STORED: ColumnId = ColumnId(3);
/// The widths of the list and of the blocks, at most and as parts of the room.
const LIST_W: f32 = 520.0;
const LIST_PART: f32 = 0.28;
const BLOCKS_W: f32 = 372.0;
const BLOCKS_PART: f32 = 0.25;
/// The least width of the steps with columns.
const WIDE: f32 = 640.0;
/// The part of the width that a test's name has beside its note.
const NAME_PART: f32 = 0.3;

#[derive(Debug, Clone, PartialEq)]
struct Row {
    name: String,
    steps: usize,
    stands: Stands,
    is_safe: bool,
    stored: Stored,
    /// Why it cannot run now.
    no_run: Option<&'static str>,
}

/// The menu of a test, in order.
const MENU: [SimulationRun; 3] = [SimulationRun::RunTest, SimulationRun::CopyTest, SimulationRun::DeleteTest];

/// The list of the tests.
#[derive(Default)]
struct List {
    cols: Vec<Column>,
    keys: Vec<usize>,
    rows: Vec<Row>,
    /// Why no test can be copied or deleted now.
    no_change: Option<&'static str>,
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
            LAST => at.stands.cell(),
            STORED if at.stored == Stored::Not => Cell::Empty,
            STORED => Cell::Text(at.stored.words().to_string()),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        let at = self.rows.get(key)?;
        match col {
            LAST => at.stands.why(),
            NAME if at.is_safe || at.steps == 0 => Some(named(&at.name).to_string()),
            NAME => Some(format!("{}\n{}", named(&at.name), tr!("simulation.tests.not_saved"))),
            _ => None,
        }
    }

    fn has_row_menu(&self) -> bool {
        true
    }

    fn row_menu(&self, key: usize) -> Vec<MenuItem> {
        let Some(at) = self.rows.get(key) else { return Vec::new() };
        let item = |label: &str, greyed: Option<&str>| MenuItem { label: label.into(), greyed: greyed.map(Into::into), key: None };
        vec![
            item(tr!("simulation.script.run"), at.no_run),
            item(tr!("commands.actions.copy"), self.no_change),
            item(tr!("commands.actions.delete"), self.no_change),
        ]
    }
}

/// The name of a test, or that it has none.
pub(in crate::simulation) fn named(name: &str) -> &str {
    if name.trim().is_empty() { tr!("simulation.tests.unnamed") } else { name }
}

/// Tests between frames.
pub(crate) struct Tests {
    list: List,
    table: Table<usize>,
    pub(in crate::simulation) blocks: Beside,
    form: Form,
    /// The setup of the test is shown in place of its steps.
    is_setup: bool,
}

impl Default for Tests {
    fn default() -> Tests {
        let cols = vec![
            Column::read(NAME.0, en!("simulation.script.name"), Width::Remainder).unsorted().holds(Holds::Item),
            Column::read(STEPS.0, en!("simulation.script.steps"), Width::Initial(56.0)).unsorted().align(Align::Right),
            Column::read(STORED.0, en!("simulation.tests.in_project_title"), Width::Initial(100.0)).unsorted(),
            Column::read(LAST.0, en!("simulation.tests.last"), Width::Initial(134.0)).unsorted(),
        ];
        Tests {
            list: List { cols, ..List::default() },
            table: plain_table("ecad.simulation.tests", "tests", ""),
            blocks: Beside::default(),
            form: Form::new(["ecad.simulation.test.start", "ecad.simulation.test.sensors", "ecad.simulation.test.figures"], true),
            is_setup: false,
        }
    }
}

impl Tests {
    /// Has the steps shown, and not the setup.
    pub(in crate::simulation) fn show_steps(&mut self) {
        self.is_setup = false;
    }
}

/// A frame in `rect`, with `add` in it.
pub(crate) fn framed(ui: &mut egui::Ui, rect: Rect, id: &str, add: impl FnOnce(&mut egui::Ui)) {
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

impl App {
    pub(super) fn tests_part(&mut self, ui: &mut egui::Ui, reading: &Arc<Reading>) {
        let room = ui.available_rect_before_wrap();
        let [first, last] = [(LIST_PART, LIST_W), (BLOCKS_PART, BLOCKS_W)].map(|(part, most)| (room.width() * part).min(most));
        let is_open = !self.simulation.manage.tests.blocks.is_closed;
        let end = if is_open { room.right() - last - space::M } else { room.right() };
        let left = Rect::from_min_max(room.min, pos2(room.left() + first, room.bottom()));
        let middle = Rect::from_min_max(pos2(left.right() + space::M, room.top()), pos2(end, room.bottom()));
        framed(ui, left, "ecad.simulation.tests.list", |ui| self.tests_list(ui));
        framed(ui, middle, "ecad.simulation.tests.open", |ui| self.open_test_part(ui, reading));
        if is_open {
            let right = Rect::from_min_max(pos2(end + space::M, room.top()), room.max);
            framed(ui, right, "ecad.simulation.tests.blocks", |ui| self.blocks_beside(ui));
        }
    }

    fn tests_list(&mut self, ui: &mut egui::Ui) {
        let editor = &self.simulation.script;
        let running = self.simulation.manage.batch.is_some().then(|| tr!("simulation.tests.running_now"));
        let no_change = self.tests_cannot_change();
        let row = |(i, t): (usize, &crate::simulation::script::Entry)| Row {
            name: t.script.test.clone(),
            steps: t.script.steps.len(),
            stands: self.stands(i),
            is_safe: t.is_safe(),
            stored: t.stored(),
            no_run: running.or_else(|| self.test_cannot_run(i)),
        };
        let rows: Vec<Row> = editor.tests.iter().enumerate().map(row).collect();
        let open = editor.open;
        let tests = &mut self.simulation.manage.tests;
        if tests.list.rows != rows || tests.list.no_change != no_change || !tests.table.built() {
            tests.list.keys = (0..rows.len()).collect();
            (tests.list.rows, tests.list.no_change) = (rows, no_change);
            renew(&mut tests.table, &tests.list);
        }
        tests.table.reveal(&[open]);
        let events = tests.table.show(ui, &tests.list);
        if let Some((place, item)) = tests.table.take_menu() {
            if place != open {
                self.show_test(place);
                self.simulation.manage.tests.is_setup = false;
            }
            if let Some(run) = MENU.get(item) {
                // An item is greyed as it was drawn; a change since then refuses it here.
                self.ribbon_run(Run::Shell(ShellRun::Simulation(*run)));
            }
            return;
        }
        for event in events {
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
            let name_w = ui.available_width() * NAME_PART;
            let mut name = script.test.clone();
            let words = tr!("simulation.script.name");
            let is_twice = editor.tests.iter().filter(|t| t.script.test == script.test).count() > 1;
            let twice = is_twice.then(|| tr!("simulation.tests.twice"));
            let field = TextEntry::new(&mut name, words).placeholder(words).author_id("ecad.simulation.tests.name").bold(true).width(name_w);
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
            ui.spacing_mut().item_spacing.x = space::S;
            if !is_setup && !is_testing {
                self.step_tools(ui);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let words = if is_setup { tr!("simulation.tests.to_steps") } else { tr!("simulation.tests.change_setup") };
                if ui.add(Button::new(words).small()).clicked() {
                    is_setup = !is_setup;
                }
                let own = summary(&script.setup, reading.drawn.names()).unwrap_or_else(|| tr!("simulation.tests.as_settings").to_string());
                let says = format!("{}: {own}", tr!("simulation.tests.setup"));
                // Cut where there is no room for all of it, and never over what is at the left.
                let width = crate::shell::bar::text_width(ui, &says, ui_type::BODY).min(ui.available_width()).max(0.0);
                ui.add_sized(vec2(width, size::CONTROL), egui::Label::new(says.as_str()).truncate()).on_hover_text(own.as_str());
            });
        });
        self.simulation.manage.tests.is_setup = is_setup;
        ui.add_space(space::S);
        let changed = if is_setup {
            self.setup_of_test(ui, &script, reading)
        } else {
            self.steps_of_test(ui, !is_testing);
            None
        };
        // What was done to the steps is there already.
        if let Some(script) = changed.or(set) {
            self.set_script(script);
        }
    }

    /// The steps, with how the test stands over them.
    fn steps_of_test(&mut self, ui: &mut egui::Ui, can_change: bool) {
        self.verdict(ui);
        self.wrong_whole(ui);
        let is_wide = ui.available_width() >= WIDE;
        let height = (ui.available_height() - size::CONTROL).max(4.0 * size::ROW_TABLE);
        if let Some(did) = self.step_list(ui, height, (can_change, is_wide)) {
            self.do_to_steps(did);
        }
        if self.simulation.script.script().steps.is_empty() {
            prim::body(ui, tr!("simulation.tests.no_steps"), true);
        }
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
