//! The demo project in the Simulation workspace, worked by the mouse as a person does.

use std::time::Duration;

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::Workspace;
use ecad_app::shell::app::App;
use ecad_app::shell::theme::Choice;
use ecad_canvas::geom::Vec2;
use ecad_electrical::devices::tags::tag_shown_of;
use ecad_engine::simulation::Trial;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::{DeviceId, PageId};
use ecad_simulation::model::{Part, Thing};
use ecad_simulation::run::{Act, State};
use ecad_widgets::Theme;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::canvas::mouse::{Collect, Deltas};
use crate::checks::ui::demo_file;
use crate::pages::project_panel::{doc, rev3_app};
use crate::shell::on_the_demo::symbol_at;

/// A slice of real time that is never over: all of a frame is done, however slow the computer is.
pub(super) const WHOLE: Duration = Duration::MAX;

/// What stands on the demo's page "Control", found by its tag wherever the page draws it.
#[derive(Clone, Copy)]
pub(super) enum OnControl {
    /// The symbol of a device that has one there.
    Symbol(&'static str),
    /// Halfway between two connection points, each a tag and a label.
    Between([(&'static str, &'static str); 2]),
}

pub(super) const BREAKER: OnControl = OnControl::Symbol("-Q03");
pub(super) const START: OnControl = OnControl::Symbol("-S02");
pub(super) const STOP: OnControl = OnControl::Symbol("-S01");
/// The contactor's coil.
pub(super) const COIL: OnControl = OnControl::Between([("K01", "A1"), ("K01", "A2")]);
/// The wire from the overload relay's contact to the coil.
pub(super) const WIRE: OnControl = OnControl::Between([("F11", "12"), ("K01", "A1")]);

/// A place to click: a point of the page that is shown, in millimetres, or what stands there.
pub(super) trait Place {
    fn at(self, s: &mut Stage) -> [f64; 2];
}

impl Place for [f64; 2] {
    fn at(self, _: &mut Stage) -> [f64; 2] {
        self
    }
}

impl Place for OnControl {
    fn at(self, s: &mut Stage) -> [f64; 2] {
        let d = doc(&mut s.h);
        let page = *d.page_order().iter().find(|p| d.pages()[*p].title == "Control").expect("the page Control");
        match self {
            OnControl::Symbol(tag) => {
                let at = symbol_at(&d, "Control", tag);
                [at.x, at.y]
            }
            OnControl::Between(ends) => {
                let [a, b] = ends.map(|(tag, label)| s.pin(page, tag, label));
                [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
            }
        }
    }
}

fn part(trial: &Trial, tag: &str) -> Part {
    let mut parts = (0..trial.run().circuit().devices.len()).map(Part);
    parts.find(|p| trial.name(Thing::Part(*p)) == tag).unwrap_or_else(|| panic!("no {tag}"))
}

pub(super) struct Stage {
    pub(super) h: Harness<'static, App>,
    pub(super) deltas: Deltas,
    folder: tempfile::TempDir,
    demo: String,
}

impl Stage {
    pub(super) fn new(theme: Theme) -> Stage {
        let folder = tempfile::tempdir().unwrap();
        let demo = demo_file(folder.path());
        let deltas = Deltas::default();
        let mut app = rev3_app();
        app.shell.state.theme = Choice::One(theme);
        app.shell.state.points_shown = false;
        let mut h = Harness::builder()
            .with_context_setup(crate::common::context)
            .with_size(vec2(1920.0, 1080.0))
            // A frame of the window, so that a contactor has its time.
            .with_step_dt(1.0 / 30.0)
            .renderer(Collect(deltas.clone()))
            .build_ui_state(
                |ui, t: &mut App| {
                    t.logic(&ui.ctx().clone());
                    t.ui(ui);
                },
                app,
            );
        h.run_steps(4);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&demo).unwrap();
        h.run_steps(4);
        Stage { h, deltas, folder, demo }
    }

    /// Where a file can be written.
    pub(super) fn file(&self, name: &str) -> String {
        self.folder.path().join(name).to_str().unwrap().to_string()
    }

    /// The window closed and opened again, with what it kept of its own.
    pub(super) fn restart(&mut self) {
        self.h.run_steps(2);
        let (shell, views) = (self.h.state().shell.state.to_stored(), self.h.state().shell.views.to_stored());
        self.h.state_mut().close_project();
        self.h.run_steps(2);
        *self.h.state_mut().simulation = Default::default();
        self.h.state_mut().shell.views = Default::default();
        self.h.state_mut().shell.load(Some(&shell), Some(&views));
        let demo = self.demo.clone();
        self.h.state_mut().open_project(&demo).unwrap();
        self.h.run_steps(4);
    }

    /// What is kept for the trials of the project.
    pub(super) fn keep(&mut self, change: impl FnOnce(&mut ecad_app::simulation::lists::View)) {
        // The project opened last is the one shown.
        let one = self.h.state_mut().shell.views.projects.values_mut().max_by_key(|p| p.opened).expect("a project was opened");
        change(&mut one.simulation);
    }

    pub(super) fn tab(&mut self, tab: ecad_app::shell::Tab) {
        self.h.state_mut().shell.state.set_tab(tab);
        self.h.run_steps(3);
    }

    pub(super) fn run(&mut self, command: &str, params: Value) -> Value {
        let done = self.h.state_mut().cad.run(command, params.clone());
        self.h.run_steps(2);
        done.unwrap_or_else(|e| panic!("{command} {params}: {e}"))
    }

    /// Show the page with this title, whole.
    pub(super) fn page(&mut self, title: &str) -> PageId {
        let d = doc(&mut self.h);
        let page = *d.page_order().iter().find(|p| d.pages()[*p].title == *title).unwrap_or_else(|| panic!("no page {title:?}"));
        self.show(page);
        page
    }

    pub(super) fn show(&mut self, page: PageId) {
        self.h.state_mut().show_page(page).unwrap();
        self.h.run_steps(4);
        self.h.state_mut().fit_sheet();
        self.h.run_steps(3);
    }

    pub(super) fn enter(&mut self) {
        self.h.state_mut().choose_workspace(Workspace::Simulation);
        self.h.run_steps(4);
        self.h.state_mut().fit_sheet();
        self.h.run_steps(3);
    }

    pub(super) fn press_ribbon(&mut self, run: SimulationRun) {
        self.h.state_mut().simulation_run(run);
        self.h.run_steps(2);
    }

    /// Ticks the line of the open list that begins with `what`, or takes its tick off.
    pub(super) fn tick(&mut self, what: &str) {
        let is_it = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.starts_with(&format!("{what}: ")));
        self.h.query_all_by_role(eframe::egui::accesskit::Role::CheckBox).find(is_it).unwrap_or_else(|| panic!("no {what}")).click();
        self.wait(1);
    }

    /// The drawing without what it says of the supply that comes in: that of the project, and that typed at a potential fed with AC.
    pub(super) fn says_no_supply(&mut self) {
        self.run("setdefault", json!({"key": "wiring.incoming_supply", "reset": true}));
        let mut table = self.run("wiresettings", json!({}))["potentials"].as_array().unwrap().clone();
        for row in table.iter_mut().filter(|row| row["supply"]["system"] != "dc") {
            row["supply"] = Value::Null;
        }
        let rows: Vec<Value> = table.iter().map(super::functions::row_of).collect();
        self.run("wiresettings", json!({"potentials": rows}));
    }

    /// Run, with the supply a person types where nothing feeds the drawing, and every breaker on.
    pub(super) fn run_fed(&mut self) {
        self.press_ribbon(SimulationRun::Run);
        self.h.state_mut().simulate_with("400/230 V 3~ 50 Hz");
        self.press_ribbon(SimulationRun::AllOn);
        self.h.run_steps(4);
    }

    pub(super) fn screen(&mut self, at: impl Place) -> Pos2 {
        let at = at.at(self);
        self.h.state().cad.canvas.xf.expect("a page is shown").to_screen(Vec2::new(at[0], at[1]))
    }

    pub(super) fn hover(&mut self, at: Pos2) {
        self.h.event(Event::PointerMoved(at));
        self.h.run_steps(2);
    }

    pub(super) fn button(&mut self, at: Pos2, button: PointerButton, pressed: bool) {
        self.h.event(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
        self.h.run_steps(1);
    }

    pub(super) fn click(&mut self, at: impl Place) {
        self.click_with(at, PointerButton::Primary);
    }

    pub(super) fn click_with(&mut self, at: impl Place, button: PointerButton) {
        let at = self.screen(at);
        self.hover(at);
        self.button(at, button, true);
        self.button(at, button, false);
    }

    /// Lets this many tenths of a second go by.
    pub(super) fn wait(&mut self, tenths: usize) {
        self.h.run_steps(3 * tenths);
    }

    /// Lets one and a half seconds go by with only so much real time for each tenth of them, and shows what is said then.
    pub(super) fn lag(&mut self, slice: Duration) {
        let project = self.h.state().project().unwrap().clone();
        let session = &mut self.h.state_mut().cad.session;
        // Once more than it takes: a look may have begun before.
        let pass = |p: &mut ecad_engine::project::Project| (0..30).for_each(|_| _ = p.trial_mut().unwrap().advance_within(100.0, slice));
        project.configure(session, pass).unwrap();
        self.h.run_steps(1);
    }

    /// How the device `tag` stands. `None`: no circuit is tried.
    pub(super) fn state(&mut self, tag: &str) -> Option<State> {
        let project = self.h.state().project().unwrap().clone();
        let session = &mut self.h.state_mut().cad.session;
        project.read(session, |p, _| p.trial().and_then(|t| t.run().state(part(t, tag)))).unwrap()
    }

    /// Does `act` to the device `tag`.
    pub(super) fn act(&mut self, tag: &str, act: fn(Part) -> Act) {
        let project = self.h.state().project().unwrap().clone();
        let session = &mut self.h.state_mut().cad.session;
        let done = project.configure(session, |p| p.trial_mut().map(|t| t.act(act(part(t, tag)))));
        done.unwrap().expect("a trial").unwrap();
        self.h.run_steps(2);
    }

    /// A page with a card of outputs and one of inputs: an output works a contactor and one a lamp, and the contactor's contact and a
    /// switch come back to inputs.
    pub(super) fn plc_page(&mut self) -> PageId {
        self.run("newpage", json!({"title": "PLC"}));
        let page = *doc(&mut self.h).page_order().last().unwrap();
        self.show(page);
        let rows = "1;signal;0\n2;signal;1\nM;common;0-1\nL+;supply in;0-1;A";
        for (symbol, tag, x, texts) in
            [("plcdq", "A91", 150.0, ["Pump on", "Running lamp"]), ("plcdi", "A92", 330.0, ["Pump is on", "Auto selected"])]
        {
            // In no node: a controller of the demo would take it.
            self.run("place", json!({"symbol": symbol, "at": [x, 150.0], "tag": tag, "node": null}));
            self.run("plcterminals", json!({"slot": format!("-{tag}"), "rows": rows}));
            for (i, text) in texts.into_iter().enumerate() {
                self.run("plcchannel", json!({"slot": format!("-{tag}"), "channel": i, "text": text}));
            }
            self.arrow_over(page, "24V", tag, "L+", 190.0);
            self.arrow_over(page, "0V", tag, "M", 190.0);
        }
        // What the outputs work, from the channel at the top down to 0V.
        for (symbol, tag, x, ends) in [("coil", "K91", 60.0, ["A1", "A2"]), ("lamp", "H91", 90.0, ["X1", "X2"])] {
            self.run("place", json!({"symbol": symbol, "at": [x, 150.0], "tag": tag}));
            let top = self.pin(page, tag, ends[0]);
            self.run("wire", json!({"points": [top, [top[0], top[1] + 40.0]]}));
            self.run("plcchannels", json!({"slot": "-A91", "from": [top[0] - 8.0, top[1] + 30.0], "to": [top[0] + 8.0, top[1] + 30.0]}));
            self.arrow_under(page, "0V", tag, ends[1], 110.0);
        }
        // What comes back to the inputs, from 24V at the top down to the channel.
        for (symbol, tag, x, ends) in [("no", "K91", 230.0, ["13", "14"]), ("sel", "S91", 260.0, ["13", "14"])] {
            self.run("place", json!({"symbol": symbol, "at": [x, 200.0], "tag": tag}));
            self.arrow_over(page, "24V", tag, ends[0], 235.0);
            let low = self.pin(page, tag, ends[1]);
            self.run("wire", json!({"points": [low, [low[0], low[1] - 50.0]]}));
            self.run("plcchannels", json!({"slot": "-A92", "from": [low[0] - 8.0, low[1] - 40.0], "to": [low[0] + 8.0, low[1] - 40.0]}));
        }
        page
    }

    pub(super) fn arrow_over(&mut self, page: PageId, name: &str, tag: &str, label: &str, y: f64) {
        let to = self.pin(page, tag, label);
        self.run("place", json!({"symbol": "continuation", "at": [to[0], y], "rotation": 180, "name": name}));
        self.run("wire", json!({"points": [[to[0], y], to]}));
    }

    pub(super) fn arrow_under(&mut self, page: PageId, name: &str, tag: &str, label: &str, y: f64) {
        let from = self.pin(page, tag, label);
        self.run("place", json!({"symbol": "continuation", "at": [from[0], y], "name": name}));
        self.run("wire", json!({"points": [from, [from[0], y]]}));
    }

    /// Where the point `label` of `tag` is on `page`.
    pub(super) fn pin(&mut self, page: PageId, tag: &str, label: &str) -> [f64; 2] {
        let d = doc(&mut self.h);
        let tagged = |c: &DeviceId| tag_shown_of(&d, *c).is_some_and(|t| t.trim_start_matches('-') == tag);
        let device = *d.devices().keys().find(|c| tagged(c)).unwrap_or_else(|| panic!("no {tag}"));
        let named = d.connection_points_of(device).filter(|(_, p)| p.label.as_deref() == Some(label));
        let at = named.filter_map(|(t, _)| connection_point_position(&d, page, t)).next();
        at.map(|p| [p.x, p.y]).unwrap_or_else(|| {
            let has: Vec<_> = d.connection_points_of(device).map(|(_, p)| p.label.as_ref().map(ToString::to_string)).collect();
            panic!("{tag}:{label} of {has:?}")
        })
    }
}

impl Stage {
    /// The value of the thing called `name`. `None`: it has none.
    pub(super) fn value(&mut self, name: &str) -> Option<String> {
        let project = self.h.state().project().unwrap().clone();
        let session = &mut self.h.state_mut().cad.session;
        let of = |t: &Trial| {
            let run = t.run();
            let all = (0..run.circuit().devices.len()).map(Part);
            let mut things = all.flat_map(|p| (0..16).flat_map(move |n| [Thing::Part(p), Thing::Output(p, n), Thing::Input(p, n)]));
            let thing = things.find(|x| t.name(*x) == name).unwrap_or_else(|| panic!("no {name}"));
            run.value(thing).map(|v| v.to_string())
        };
        project.read(session, |p, _| p.trial().and_then(of)).unwrap()
    }

    /// A page with a pressure transmitter of 0..10 bar in its loop into an analogue input, and an analogue output wired to the other.
    pub(super) fn analogue_page(&mut self) -> PageId {
        self.run("newpage", json!({"title": "Analogue"}));
        let page = *doc(&mut self.h).page_order().last().unwrap();
        self.show(page);
        let rows = "M;common;0-1\nL+;supply in;0-1;A";
        for (symbol, tag, x, texts) in
            [("plcao", "A93", 265.0, ["Speed setpoint", "Spare"]), ("plcai", "A94", 345.0, ["Line pressure", "Speed setpoint read back"])]
        {
            // In no node: a controller of the demo would take it.
            self.run("place", json!({"symbol": symbol, "at": [x, 150.0], "tag": tag, "node": null}));
            self.run("plcterminals", json!({"slot": format!("-{tag}"), "rows": rows}));
            for (i, text) in texts.into_iter().enumerate() {
                self.run("plcchannel", json!({"slot": format!("-{tag}"), "channel": i, "text": text}));
            }
            self.arrow_over(page, "24V", tag, "L+", 200.0);
            self.arrow_over(page, "0V", tag, "M", 200.0);
        }
        self.run("place", json!({"symbol": "pressuretx", "at": [105.0, 205.0], "tag": "B91"}));
        for (key, value) in [("rating.signal", "4..20 mA"), ("rating.range", "0..10 bar")] {
            self.run("setprop", json!({"device": "-B91", "key": key, "value": value}));
        }
        self.arrow_over(page, "24V", "B91", "+", 240.0);
        let low = self.pin(page, "B91", "-");
        self.run("wire", json!({"points": [low, [low[0], 140.0]]}));
        self.run("wire", json!({"points": [[185.0, 220.0], [185.0, 140.0]]}));
        for (slot, point, x, y) in [("-A94", "I+", low[0], 150.0), ("-A93", "+", 185.0, 210.0), ("-A94", "I+", 185.0, 150.0)] {
            self.run("plcchannels", json!({"slot": slot, "point": point, "from": [x - 8.0, y], "to": [x + 8.0, y]}));
        }
        page
    }
}
