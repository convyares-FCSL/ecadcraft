//! **Manage**: the tests ([`tests_part`]), what came of them and the PDF of that ([`export`], of what [`results`] keeps), the names of a
//! person's own PLC ([`crate::plc_link::names`]), and how the circuit is set up ([`settings`]), where the page stands on Live.
//!
//! # Semantics
//! - The trial on Live goes on, or stands as it was.
//! - What is typed here is held against the drawing as it is now ([`Reading`]), whether a trial runs or not.
//! - Tests are run here without the page ([`Batch`]), some milliseconds in each frame, so that the window never stands still. Leaving
//!   Simulation ends them.
//! - Each of the four has buttons of its own in the ribbon, and none of them changes what another shows. **Export PDF** found by its name leads
//!   to Results from anywhere.
//! - It is the window's own state on this computer, and what a person adds to the project is there too ([`super::in_project`]).

pub(crate) mod export;
mod form;
mod given;
pub(crate) mod results;
mod settings;
mod step_table;
mod tests_part;

pub(crate) use tests_part::framed;
pub(super) use tests_part::named;

use std::sync::Arc;
use std::time::Duration;

use ecad_engine::simulation::batch::Batch;
use ecad_engine::simulation::drawn::{Drawn, Grey, Listed};
use ecad_engine::simulation::results::RanOn;
use ecad_engine::simulation::things::Kept as Id;
use ecad_model::connectivity::supply::Supply;
use ecad_model::{DeviceId, PageId, Pt};
use ecad_simulation::model::Thing;
use ecad_simulation::script::{NotRun, Script};
use ecad_simulation::setup::Setup;
use ecad_simulation::setup::kinds::GivenKind;
use ecad_text_macros::tr;
use ecad_widgets::pick::{PickItem, PickList};
use ecad_widgets::prim::{self, Button, Segmented, Tone};
use ecad_widgets::table::{Changed, Table, TableEvent, TableSource};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Rect, vec2};

use super::script::{Kept, Tab as ScriptTab};
use super::words;
use crate::commands::ribbon::SimulationRun;
use crate::shell::app::App;
use crate::shell::pick::PickFor;
use crate::shell::ribbon::Greyed;
use crate::shell::{Tab, Workspace};

/// The time tests get in a frame.
const SLICE: Duration = Duration::from_millis(10);
/// The most rows of a table among others that are seen at once.
const SEEN: usize = 12;

/// What Manage shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Part {
    #[default]
    Tests,
    Results,
    /// Which variable of a PLC each channel is ([`crate::plc_link::names`]).
    Plc,
    Settings,
}

const PARTS: [Part; 4] = [Part::Tests, Part::Results, Part::Plc, Part::Settings];

/// The drawing as it is now, as a circuit with the names of its things.
pub(crate) struct Reading {
    pub(crate) drawn: Drawn,
    /// All its things, the sensors, and what a sensor can follow, to pick from.
    pub(super) all: PickList,
    pub(super) sensors: PickList,
    pub(super) followed: PickList,
    pub(super) grey: Vec<Grey>,
}

/// What a [`Reading`] is of: the project, how many changes it had, the supply that comes in, and what a person says devices are.
type Of = (String, u64, Option<Supply>, Vec<GivenKind>);

/// Manage between frames.
#[derive(Default)]
pub(crate) struct Manage {
    pub(crate) part: Part,
    reading: Option<(Of, Arc<Reading>)>,
    pub(crate) settings: settings::Settings,
    pub(super) tests: tests_part::Tests,
    pub(crate) results: results::Results,
    /// The settings that the project keeps.
    pub(super) shared: Option<super::in_project::Shared>,
    /// The tests that run now, and what they run on.
    pub(super) batch: Option<(Batch, RanOn)>,
    /// What Results shows of them, and what goes into the PDF.
    pub(super) export: export::Export,
    /// Why tests did not begin.
    pub(super) refused: Option<String>,
    /// The drawing that the tests and the settings were held against last, the trial that ran then, and whether Manage was shown.
    pub(super) held_on: Option<(Arc<Reading>, Option<u64>, bool)>,
    /// What to go to once the page is there.
    go: Option<Id>,
}

impl Manage {
    /// Has it show the tests.
    pub(super) fn show_tests(&mut self) {
        self.part = Part::Tests;
    }

    /// Another project is shown.
    pub(super) fn forget(&mut self) {
        *self = Manage { part: self.part, results: std::mem::take(&mut self.results), ..Manage::default() };
    }
}

impl Reading {
    fn new(drawn: Drawn) -> Reading {
        // A name that stands for its thing alone.
        let things: Vec<Listed> = drawn.things().into_iter().filter(|l| drawn.names().find(&l.name) == Some(l.thing)).collect();
        let item = |l: &Listed| {
            let group = match l.thing {
                Thing::Part(_) => tr!("devices.panel.devices"),
                Thing::Output(..) | Thing::Input(..) => tr!("simulation.names.channels"),
                Thing::Mains(_) => tr!("simulation.names.mains"),
                Thing::Wire(_) => tr!("devices.renumber_dialog.wires"),
            };
            let text = if l.words.is_empty() { l.name.clone() } else { format!("{}  {}", l.name, l.words) };
            (group.to_string(), PickItem { group: group.to_string(), text, value: l.name.clone(), swatch: None, off: None })
        };
        let list = |of: &dyn Fn(&Listed) -> bool| {
            let mut items: Vec<PickItem> = Vec::new();
            // Those of a group follow one another.
            for group in
                [tr!("devices.panel.devices"), tr!("simulation.names.channels"), tr!("simulation.names.mains"), tr!("devices.renumber_dialog.wires")]
            {
                items.extend(things.iter().filter(|l| of(l)).map(item).filter(|(of, _)| of == group).map(|(_, item)| item));
            }
            PickList { items, find: tr!("simulation.names.find").to_string(), ..PickList::default() }
        };
        Reading {
            all: list(&|_| true),
            sensors: list(&|l| drawn.is_sensor(l.thing)),
            followed: list(&|l| drawn.can_be_followed(l.thing)),
            grey: drawn.grey(),
            drawn,
        }
    }
}

/// Shows `table` among other things: as high as its rows, and in pages where they are many.
pub(super) fn low_table<S: TableSource>(ui: &mut egui::Ui, table: &mut Table<S::Key>, source: &S) -> Vec<TableEvent<S::Key>> {
    let rows = source.keys().len();
    if rows == 0 {
        // What it says then.
        return ui.allocate_ui(vec2(ui.available_width(), size::ROW_TABLE), |ui| table.show(ui, source)).inner;
    }
    let page_bar = if rows > SEEN { size::ROW_TABLE } else { 0.0 };
    // A page keeps room for its bar, also where there is none.
    let high = size::ROW_TABLE * (rows.min(SEEN) + 2) as f32 + page_bar;
    let size = vec2(ui.available_width(), high);
    let (rect, _) = ui.allocate_exact_size(vec2(size.x, high - size::ROW_TABLE + page_bar), egui::Sense::hover());
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(rect.min, size)).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    table.show(&mut child, source)
}

/// A table of Manage: no search, no export, in the order of what it shows.
pub(crate) fn plain_table<K: Copy + Ord + std::hash::Hash + std::fmt::Debug>(
    salt: &'static str, name: &'static str, empty: &'static str,
) -> Table<K> {
    let mut table = Table::new(salt, name);
    (table.toolbar, table.empty) = (false, empty);
    table
}

/// Has `table` show what `source` has now.
pub(crate) fn renew<S: TableSource>(table: &mut Table<S::Key>, source: &S) {
    table.update(source, Changed::All);
}

impl super::Simulation {
    /// Brings the marks of the list that Manage shows up to date; the row whose checks were asked for. `plc`: the link, whose names are one of them.
    pub(crate) fn follow_marks(
        &mut self, plc: &mut crate::plc_link::PlcLink, doc: &ecad_model::Document, marks: Option<&ecad_electrical::checks::marks::Marks>,
    ) -> Option<crate::checks::column::Asked> {
        match self.manage.part {
            Part::Plc => plc.names.follow_marks(doc, marks),
            Part::Settings => self.manage.settings.follow_marks(doc, marks),
            Part::Tests | Part::Results => None,
        }
    }
}

impl App {
    /// The drawing as it is now, read again where it changed. `None`: no project is open, or it is busy.
    pub(super) fn drawn(&mut self) -> Option<Arc<Reading>> {
        let key = self.project_key()?;
        let Setup { supply, kinds, .. } = self.simulation_view().setup;
        let project = self.project.clone()?;
        let head = project.read(&mut self.cad.session, |p, _| p.ledger.head()).ok()?;
        let of = (key, head, supply, kinds);
        if let Some((was, reading)) = &self.simulation.manage.reading
            && *was == of
        {
            return Some(reading.clone());
        }
        let doc = project.read(&mut self.cad.session, |p, _| p.ledger.shared()).ok()?;
        let reading = Arc::new(Reading::new(Drawn::new(doc, supply, &of.3)));
        self.simulation.manage.reading = Some((of, reading.clone()));
        Some(reading)
    }

    /// What Manage does in a frame, shown or not: tests go on, and results that were read are taken.
    pub(super) fn manage_goes_on(&mut self, ctx: &egui::Context) {
        self.take_results(ctx);
        self.export_goes_on(false);
        if !self.results_shown() {
            self.simulation.manage.export.forget_path();
        }
        let Some((batch, on)) = &mut self.simulation.manage.batch else { return };
        ctx.request_repaint();
        match batch.go_on(SLICE) {
            Ok(None) => {}
            Ok(Some(came)) => {
                let on = on.clone();
                let beside = batch.take_beside();
                self.simulation.manage.batch = None;
                self.note_result(came, on, beside);
                self.export_goes_on(true);
            }
            Err(why) => (self.simulation.manage.batch, self.simulation.manage.refused) = (None, Some(words::refusal(&why))),
        }
    }

    /// Goes to the device Manage led to, now that its page can be shown.
    pub(super) fn go_where_manage_leads(&mut self) {
        let Some(id) = self.simulation.manage.go.take() else { return };
        let near = self.panel.active;
        let place: Option<(PageId, Pt)> = match &id {
            Id::Device { device, .. } => {
                self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.symbol_place(*device, near)).ok()).flatten()
            }
            Id::Output { .. } | Id::Input { .. } | Id::Wire(_) | Id::Mains(_) => {
                self.circuit(|p, t| p.trial_place(t, t.thing_of(&id)?, near)).flatten()
            }
        };
        self.go_to_simulated(place);
    }

    /// Shows `device` on its page, in Live.
    fn go_to_drawn(&mut self, device: DeviceId) {
        self.simulation.manage.go = Some(Id::Device { device, part: None });
        self.shell.state.set_tab(Tab::Live);
    }

    /// Shows `thing` on its page, in Live.
    pub(super) fn go_to_drawn_thing(&mut self, thing: Thing) {
        self.simulation.manage.go = self.circuit(|_, t| t.kept(thing)).flatten();
        self.shell.state.set_tab(Tab::Live);
    }

    fn no_change_while_testing(&self) -> Option<&'static str> {
        self.simulation.script.at.is_some().then(|| tr!("simulation.script.is_running"))
    }

    /// Why no test can be copied or deleted now.
    fn tests_cannot_change(&self) -> Option<&'static str> {
        let editor = &self.simulation.script;
        let is_none = || (editor.tests.len() == 1 && editor.script() == &super::script::empty()).then(|| tr!("simulation.tests.none_open"));
        self.no_change_while_testing().or_else(is_none)
    }

    /// Whether a button for the tests can run now, and why not.
    pub(super) fn test_run_enabled(&self, run: SimulationRun) -> Result<(), Greyed> {
        let editor = &self.simulation.script;
        let testing = self.no_change_while_testing();
        let no_dialog = self.typed_paths().then(|| tr!("simulation.script.no_dialog"));
        let none = editor.tests.iter().all(|t| t.script.steps.is_empty()).then(|| tr!("simulation.tests.none_to_run"));
        let no_steps = editor.script().steps.is_empty().then(|| tr!("simulation.script.no_steps_to_run"));
        let running = self.simulation.manage.batch.is_some().then(|| tr!("simulation.tests.running_now"));
        let why = match run {
            SimulationRun::NewTest => testing,
            SimulationRun::CopyTest | SimulationRun::DeleteTest => self.tests_cannot_change(),
            SimulationRun::RunTest => running.or(self.test_meant().map_or_else(Some, |place| self.test_cannot_run(place))),
            SimulationRun::RunAll if running.is_some() => None,
            SimulationRun::RunAll => none,
            SimulationRun::LoadTests => testing.or(no_dialog),
            SimulationRun::SaveTest => no_steps.or(no_dialog),
            SimulationRun::SaveAll => none.or(no_dialog),
            SimulationRun::AddToProject => testing.or_else(|| self.cannot_add_to_project()),
            SimulationRun::TakeOut => testing.or_else(|| self.cannot_take_out()),
            SimulationRun::ExportTests => self.export_off(),
            SimulationRun::SaveResult => (!self.has_result()).then(|| tr!("simulation.results.none")).or(no_dialog),
            SimulationRun::Run
            | SimulationRun::Pause
            | SimulationRun::Step
            | SimulationRun::Reset
            | SimulationRun::Stop
            | SimulationRun::AllOn
            | SimulationRun::AllOff
            | SimulationRun::Speed
            | SimulationRun::Cut
            | SimulationRun::SupplyLost
            | SimulationRun::MendAll
            | SimulationRun::ReleaseAll
            | SimulationRun::Plc(_)
            | SimulationRun::Flow
            | SimulationRun::Potentials
            | SimulationRun::Figures
            | SimulationRun::Graph => None,
        };
        why.map_or(Ok(()), |why| Err(Greyed::from(why)))
    }

    /// Runs a button for the tests.
    pub(super) fn run_of_tests(&mut self, run: SimulationRun) {
        match run {
            SimulationRun::NewTest => {
                let name = self.simulation.script.free_name(tr!("simulation.tests.new_name"));
                let script = ecad_simulation::script::Script { test: name, ..super::script::empty() };
                self.add_test(script, false);
            }
            SimulationRun::CopyTest => {
                let mut script = self.simulation.script.script().clone();
                script.test = self.simulation.script.free_name(&script.test);
                self.add_test(script, false);
            }
            SimulationRun::DeleteTest => self.delete_test(),
            SimulationRun::RunTest => {
                if let Ok(place) = self.test_meant() {
                    self.run_one_apart(place);
                }
            }
            SimulationRun::RunAll if self.simulation.manage.batch.is_some() => self.simulation.manage.batch = None,
            SimulationRun::RunAll => {
                // The empty one that stands where there is none is no test.
                let tests: Vec<Script> = self.tests_there().filter_map(|i| self.simulation.script.tests.get(i)).map(|t| t.script.clone()).collect();
                self.run_tests_apart(&tests);
            }
            SimulationRun::LoadTests => self.choose_file(PickFor::Test),
            SimulationRun::SaveTest => self.choose_file(PickFor::SaveTest(Kept::Test)),
            SimulationRun::SaveAll => self.choose_file(PickFor::SaveTest(Kept::All)),
            SimulationRun::AddToProject => return self.add_to_project(),
            SimulationRun::TakeOut => return self.take_out_of_project(),
            SimulationRun::ExportTests if self.results_shown() => self.export_now(),
            SimulationRun::ExportTests => self.show_results(),
            SimulationRun::SaveResult => self.choose_file(PickFor::SaveTest(Kept::Ran)),
            SimulationRun::Run
            | SimulationRun::Pause
            | SimulationRun::Step
            | SimulationRun::Reset
            | SimulationRun::Stop
            | SimulationRun::AllOn
            | SimulationRun::AllOff
            | SimulationRun::Speed
            | SimulationRun::Cut
            | SimulationRun::SupplyLost
            | SimulationRun::MendAll
            | SimulationRun::ReleaseAll
            | SimulationRun::Plc(_)
            | SimulationRun::Flow
            | SimulationRun::Potentials
            | SimulationRun::Figures
            | SimulationRun::Graph => {}
        }
        // A test that is run in Results is looked at there. The rest is done to the tests.
        if self.simulation.manage.part != Part::Results {
            self.simulation.manage.part = Part::Tests;
        }
    }

    /// Whether Results is what is seen.
    pub(super) fn results_shown(&self) -> bool {
        self.manage_shown() && self.simulation.manage.part == Part::Results
    }

    /// Whether Settings is what is seen.
    pub(super) fn settings_shown(&self) -> bool {
        self.manage_shown() && self.simulation.manage.part == Part::Settings
    }

    /// Goes to Results, from anywhere.
    fn show_results(&mut self) {
        self.choose_workspace(Workspace::Simulation);
        self.shell.state.set_tab(Tab::Manage);
        self.simulation.manage.part = Part::Results;
    }

    /// The test that **Run test** means: in Results the one whose page is shown, else the one that is open. Why there is none.
    fn test_meant(&self) -> Result<usize, &'static str> {
        if self.results_shown() { self.test_picked() } else { Ok(self.simulation.script.open) }
    }

    /// Begins the test at `place`, without the page.
    fn run_one_apart(&mut self, place: usize) {
        let Some(script) = self.simulation.script.tests.get(place).map(|t| t.script.clone()) else { return };
        self.simulation.manage.refused = None;
        let view = self.simulation_view();
        let settings = view.setup;
        let Some(key_head) = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.ledger.shared()).ok()) else { return };
        let drawn = Drawn::new(key_head, settings.supply, &settings.kinds);
        match Batch::one(drawn, &script, &settings, &view.graph) {
            Ok(batch) => self.simulation.manage.batch = self.tests_on(batch.tests()).map(|on| (batch, on)),
            Err(why) => self.simulation.manage.refused = Some(words::refusal(&why)),
        }
    }

    /// Says at each of these tests why it does not run with the others. What came of it before counts no more.
    fn note_not_run(&mut self, tests: &[NotRun]) {
        for of in tests {
            let why = words::not_run(of);
            for entry in self.simulation.script.tests.iter_mut().filter(|t| t.script.test == of.test) {
                entry.went(None, None);
                entry.not_run = Some(why.clone());
            }
        }
        if !tests.is_empty() {
            self.keep_tests();
        }
    }

    /// Simulation ▸ Manage.
    pub(crate) fn simulation_manage(&mut self, ui: &mut egui::Ui, main: Rect) {
        crate::shell::fill(ui, main, ecad_widgets::SHELL.backdrop);
        crate::shell::in_rect(ui, main.shrink2(vec2(space::L, 0.0)), "ecad.simulation.manage", |ui| {
            ui.spacing_mut().item_spacing = vec2(space::M, space::S);
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                ui.set_min_height(size::CONTROL);
                let words =
                    [tr!("simulation.manage.tests"), tr!("simulation.manage.results"), tr!("shell.workspace.plc_tab"), tr!("publish.settings")];
                let mut at = PARTS.iter().position(|p| *p == self.simulation.manage.part).unwrap_or(0);
                Segmented::new(&mut at, &words).name("ecad.simulation.manage.part").show(ui);
                self.simulation.manage.part = PARTS.get(at).copied().unwrap_or_default();
                let how = match self.simulation.manage.part {
                    Part::Results => tr!("simulation.export.how"),
                    Part::Plc => tr!("simulation.plc.manage_how"),
                    Part::Tests | Part::Settings => tr!("simulation.manage.where"),
                };
                prim::note(ui, how, Tone::Neutral);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.batch_line(ui));
            });
            ui.add_space(space::XS);
            let Some(reading) = self.drawn() else {
                prim::body(ui, tr!("simulation.manage.busy"), true);
                return;
            };
            match self.simulation.manage.part {
                Part::Tests => self.tests_part(ui, &reading),
                Part::Results => self.results_part(ui),
                Part::Plc => self.plc_part(ui, &reading),
                Part::Settings => self.settings_part(ui, &reading),
            }
        });
    }

    /// The tests that run now, and what stops them.
    fn batch_line(&mut self, ui: &mut egui::Ui) {
        if let Some((batch, _)) = &self.simulation.manage.batch {
            let [done, of] = batch.count();
            let words = tr!("simulation.tests.running", n = (done + 1).min(of), of = of, name = batch.name().to_string());
            if ui.add(Button::new(tr!("simulation.script.stop")).kind(prim::Kind::Danger).small()).clicked() {
                self.simulation.manage.batch = None;
            }
            prim::body(ui, &words, false);
        } else if let Some(why) = self.simulation.manage.refused.as_ref().or(self.simulation.script.failed.as_ref()) {
            let shown = prim::note(ui, why, Tone::Error);
            ecad_widgets::live::announce_new(&shown.ctx, "ecad.simulation.manage.refused", why);
        } else {
            let left: Vec<(&str, &str)> =
                self.simulation.script.tests.iter().filter_map(|t| Some((named(&t.script.test), t.not_run.as_deref()?))).collect();
            if left.is_empty() {
                return;
            }
            let says = tr!("simulation.tests.n_did_not_run", n = left.len());
            let each = left.iter().map(|(name, why)| format!("{name}: {why}")).collect::<Vec<_>>().join("\n");
            let shown = prim::note(ui, &says, Tone::Warning);
            ecad_widgets::live::announce_new(&shown.ctx, "ecad.simulation.manage.refused", &says);
            shown.on_hover_text(each);
        }
    }

    /// Changes the setup of the project. A test shown is held against it again.
    pub(super) fn set_settings(&mut self, setup: Setup) {
        let setup = self.drawn().map(|reading| reading.drawn.held_setup(&setup)).unwrap_or(setup);
        self.keep_simulation_view(|v| v.setup = setup);
        self.simulation.bar.supply = None;
        self.check_script();
    }

    /// Opens the test at `place` in Tests.
    fn show_test(&mut self, place: usize) {
        self.open_test(place);
        self.simulation.script.tab = ScriptTab::Steps;
    }
}
