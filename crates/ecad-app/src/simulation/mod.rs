//! The **Simulation** workspace: **Live**, the project's pages with the circuit working on them, and **Manage** ([`manage`]), how it is set
//! up, the tests and what came of them. The trial itself is the engine's ([`ecad_engine::simulation`]); here is what a person sees of it and
//! does to it.
//!
//! # Semantics
//! - Entering the workspace starts nothing: **Run** does, and where the drawing does not say what feeds it gives a supply that suits, and
//!   says so ([`App::feed_at_once`]). Leaving it, closing the project or **Stop** ends the trial, and nothing of it
//!   stays. While there is one the engine refuses every change of the project.
//! - It paints over the page ([`paint`], from a [`scene`] made once for each picture) and takes the mouse there ([`mouse`]): nothing is
//!   selected and nothing is drawn. What gives a value has a [`slider`] on the page.
//! - What a device does that the drawing does not say it of is given by a person ([`kind`]).
//! - The tiles over the page and the rows under them ([`bar`], drawn by [`tile`]) say what goes on and what waits for the
//!   person; the cards at the right ([`panel`]) are **Operate** and **Watch** ([`lists`]), a test built step by step ([`script`], of ready-made [`blocks`], shown as a [`step_list`]; how it went is said by [`stands`]) and what is wrong ([`check`]); the
//!   [`graph`] at the foot of the page has what things did over time.
//! - The trial can be joined to a person's own PLC program ([`crate::plc_link`]).
//! - It repaints only while something moves, at most 30 times a second; a running circuit with nothing moving on the page ten times, for
//!   its clock.
//! - What it shows, its lists and the supply a person gave are the window's own, never the project's.

pub(crate) mod bar;
mod blocks;
pub(crate) mod check;
pub mod graph;
pub mod graph_time;
pub(crate) mod in_project;
pub(crate) mod kind;
pub mod lists;
mod load;
pub(crate) mod looks;
pub(crate) mod manage;
pub(crate) mod mouse;
pub(crate) mod paint;
pub(crate) mod panel;
mod pickers;
mod ribbon;
pub(crate) mod scene;
pub mod script;
mod sentence;
pub(crate) mod slider;
mod stands;
mod step_list;
mod steps;
pub(crate) mod tile;
pub(crate) mod words;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use ecad_engine::Project;
use ecad_engine::simulation::{DrawnPage, NotDone, Picture, STEP_MS, Shows, Trial};
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::palette::Color;
use ecad_model::{PageId, PotentialId};
use ecad_simulation::model::Thing;
use ecad_simulation::run::{Act, State};
use ecad_simulation::setup::Setup;
use ecad_simulation::setup::kinds::GivenKind;
use eframe::egui::{self, Rect};

use crate::shell::app::App;
use crate::shell::{Tab, Workspace};

/// The name of the workspace, on what it refuses.
const NAME: &str = "Simulation";
/// How long a press lasts at least, in milliseconds of the circuit: longer than a contactor takes, so that a short click works it.
const PRESS_MS: u64 = 60;
/// From one picture to the next while something moves, while only the clock does, and while only what went wrong flashes.
const MOVING: Duration = Duration::from_millis(33);
const TICKING: Duration = Duration::from_millis(100);
const FLASHING: Duration = Duration::from_millis(350);

/// Something held down until the button of the mouse comes up.
#[derive(Debug, Clone, Copy)]
struct Held {
    thing: Thing,
    let_go: Act,
    /// When it was pressed, on the clock of the circuit.
    since_ms: u64,
    released: bool,
}

/// What the window keeps of the trial shown.
pub struct Simulation {
    /// A trial was begun here and is there still.
    is_on: bool,
    /// The supply the trial was given.
    supply: Option<Supply>,
    /// The setup of the project when the trial began.
    began: Setup,
    /// What it was told of devices the drawing says nothing of.
    kinds: Vec<GivenKind>,
    /// Counts the trials.
    serial: u64,
    /// What is shown on the page, also for the next trial.
    pub(crate) shows: Shows,
    /// The window's time when the trial last went on, in seconds.
    at: Option<f64>,
    /// A click cuts a wire, or mends one.
    pub(crate) is_cutting: bool,
    held: Option<Held>,
    /// The list under **Supply lost** is open.
    sources: bool,
    /// The list under **Speed** is open.
    speeds: bool,
    /// How many times as fast as real time it goes, also the next trial.
    speed: f64,
    /// The milliseconds of a single step.
    step_ms: u32,
    pub(crate) mouse: mouse::Mouse,
    pub(crate) bar: bar::Bar,
    pub(crate) panel: panel::Panel,
    pub(crate) check: check::Check,
    pub(crate) script: script::Editor,
    pub(crate) graph: graph::Graph,
    /// Large, and moved with the rest: on the heap.
    pub(crate) manage: Box<manage::Manage>,
    /// The form of a kind, while it is open.
    giving: Option<Box<kind::Giving>>,
    /// What was clicked on the page last.
    last: Option<Thing>,
    lists: lists::Lists,
    /// The page shown while nothing runs, of the drawing as it was read.
    rest: Option<AtRest>,
    scene: Option<scene::Scene>,
    /// What the symbols of the page shown look like, and the trial and the page they are for.
    looks: Option<((u64, PageId), looks::Looks)>,
    /// The colour of each potential, and the trial and the sheet they are for.
    colours: Option<((u64, &'static str), BTreeMap<PotentialId, Color>)>,
    /// The drawing whose objects are left out of every pick.
    left_out: Option<(u64, u64)>,
    /// The drawing and the settings as they are now, for what a test ran on.
    today: Option<stands::Today>,
    now: Now,
}

impl Default for Simulation {
    fn default() -> Simulation {
        Simulation {
            is_on: false,
            supply: None,
            began: Setup::default(),
            kinds: Vec::new(),
            serial: 0,
            shows: Shows::default(),
            at: None,
            is_cutting: false,
            held: None,
            sources: false,
            speeds: false,
            speed: 1.0,
            step_ms: STEP_MS,
            mouse: Default::default(),
            bar: Default::default(),
            panel: Default::default(),
            check: Default::default(),
            rest: None,
            script: Default::default(),
            graph: Default::default(),
            manage: Default::default(),
            giving: None,
            last: None,
            lists: Default::default(),
            scene: None,
            looks: None,
            colours: None,
            left_out: None,
            today: None,
            now: Now::default(),
        }
    }
}

impl std::fmt::Debug for Simulation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("simulation").field("is_on", &self.is_on).field("is_cutting", &self.is_cutting).finish_non_exhaustive()
    }
}

/// The drawing as it was read, and a page of it.
type AtRest = (Arc<manage::Reading>, PageId, Arc<DrawnPage>);

/// How the trial stands in this frame.
#[derive(Debug, Clone, Default)]
struct Now {
    moved: Option<(u64, u64)>,
    is_running: bool,
    ms: u64,
    is_faulty: bool,
    /// An input of a PLC is forced.
    is_forcing: bool,
    /// A test works the circuit.
    is_testing: bool,
    /// How many times real time it goes while it can't keep up with its speed.
    lags: Option<f64>,
}

impl App {
    /// Whether Simulation shows a page, so that the page's own picking and tools rest.
    pub(crate) fn simulation_shown(&self) -> bool {
        self.shell.state.workspace == Workspace::Simulation
    }

    /// Whether Simulation ▸ Manage is shown.
    pub(crate) fn manage_shown(&self) -> bool {
        self.simulation_shown() && self.shell.state.tab() == Tab::Manage
    }

    /// Whether a circuit is being tried.
    pub fn is_simulating(&self) -> bool {
        self.simulation.is_on
    }

    /// Whether time passes for the trial, and no test drives it: what goes on in it goes over a link to a PLC.
    pub(crate) fn is_trial_going(&self) -> bool {
        self.simulation.now.is_running && !self.simulation.now.is_testing
    }

    /// How fast the trial really goes, while the computer can't keep up with the speed that was picked.
    pub(crate) fn trial_lags(&self) -> Option<f64> {
        self.simulation.now.lags
    }

    /// Whether a test works the circuit.
    pub(crate) fn is_trial_testing(&self) -> bool {
        self.simulation.now.is_testing
    }

    /// Which trial it is, counted. `None`: nothing is tried.
    pub(crate) fn trial_serial(&self) -> Option<u64> {
        self.simulation.is_on.then_some(self.simulation.serial)
    }

    /// What of a trial the page shows, also of the next.
    pub fn simulation_shows(&self) -> Shows {
        self.simulation.shows
    }

    /// Reads the project and its trial. `None`: there is none.
    pub(crate) fn trial<R>(&mut self, f: impl FnOnce(&Project, &Trial) -> R) -> Option<R> {
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| p.trial().map(|t| f(p, t))).ok()?
    }

    /// Reads the circuit of the project: the one that is tried, else the drawing's, at rest. `None`: the project is busy.
    pub(crate) fn circuit<R>(&mut self, f: impl FnOnce(&Project, &Trial) -> R) -> Option<R> {
        if self.simulation.is_on {
            return self.trial(f);
        }
        let reading = self.drawn()?;
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| f(p, reading.drawn.rest())).ok()
    }

    /// What the circuit at rest has on `page`.
    fn page_at_rest(&mut self, page: PageId) -> Option<(Arc<manage::Reading>, Arc<DrawnPage>)> {
        let reading = self.drawn()?;
        if let Some((of, on, drawn)) = &self.simulation.rest
            && Arc::ptr_eq(of, &reading)
            && *on == page
        {
            return Some((reading, drawn.clone()));
        }
        let p = self.project.clone()?;
        let drawn = Arc::new(p.read(&mut self.cad.session, |p, _| p.drawn_page(&reading.drawn, page)).ok()??);
        self.simulation.rest = Some((reading.clone(), page, drawn.clone()));
        Some((reading, drawn))
    }

    /// What the circuit has on `page`: with its lines while it is tried, its symbols alone at rest.
    fn circuit_picture(&mut self, page: PageId) -> Option<Arc<Picture>> {
        if self.simulation.is_on {
            return self.trial_mut(|p| p.trial_picture(page)).flatten();
        }
        self.page_at_rest(page).map(|(_, on)| on.picture.clone())
    }

    /// Works the trial of the project. It is what the window shows, never the design.
    pub(crate) fn trial_mut<R>(&mut self, f: impl FnOnce(&mut Project) -> R) -> Option<R> {
        let p = self.project.clone()?;
        p.configure(&mut self.cad.session, f).ok()
    }

    /// Does something to the circuit, on the page shown.
    pub(crate) fn simulate_act(&mut self, act: Act) {
        if let Err(why) = self.try_act(act) {
            self.refuse(crate::text::label(NAME), words::not_done(&why), None);
        }
    }

    /// [`App::simulate_act`], for one that says itself why it was not done.
    fn try_act(&mut self, act: Act) -> Result<(), NotDone> {
        let page = self.panel.active;
        self.trial_mut(|p| p.trial_mut().map(|t| t.act_on(act, page))).flatten().unwrap_or(Ok(()))
    }

    /// Holds `thing` by `press` until the button of the mouse comes up; a `tap` lets go by itself.
    pub(crate) fn simulate_hold(&mut self, thing: Thing, press: Act, let_go: Act, tap: bool) {
        self.simulate_let_go();
        if let Err(why) = self.try_act(press) {
            self.refuse(crate::text::label(NAME), words::not_done(&why), None);
            return;
        }
        let since_ms = self.trial(|_, t| t.run().now_ms()).unwrap_or(0);
        self.simulation.held = Some(Held { thing, let_go, since_ms, released: tap });
    }

    fn simulate_let_go(&mut self) {
        if let Some(held) = self.simulation.held.take() {
            self.simulate_act(held.let_go);
        }
    }

    /// Whether `thing` is held down now.
    pub(crate) fn is_held(&self, thing: Thing) -> bool {
        self.simulation.held.is_some_and(|h| h.thing == thing)
    }

    /// The trial's part of a frame, before anything is drawn: it ends where the workspace was left, and else its time goes on.
    pub(crate) fn simulation_goes_on(&mut self, ctx: &egui::Context) {
        let here = self.simulation_shown() && self.project_open();
        self.simulation_picks_nothing(here);
        if !here {
            if self.simulation.is_on {
                self.stop_simulation();
            }
            // Tests that run stop there too.
            self.simulation.manage.batch = None;
            if !self.project_open() {
                self.simulation.script.of = None;
            }
            return;
        }
        let is_over = self.simulation.is_on && self.trial(|_, _| ()).is_none();
        self.read_kept();
        self.hold_tests();
        self.read_today();
        self.manage_goes_on(ctx);
        self.ask_about_tests(ctx);
        self.give_a_kind(ctx);
        self.plc_goes_on(ctx);
        if is_over {
            // The project ended it: another state of it is shown, or another project.
            self.want_no_plc();
            self.forget_simulation();
        }
        if !self.simulation.is_on {
            if !self.manage_shown() {
                self.read_lists();
            }
            return;
        }
        let window_s = ctx.input(|i| i.time);
        let went_ms = self.simulation.at.replace(window_s).map_or(0.0, |was| (window_s - was) * 1000.0);
        let step_ms = self.shell.state.calculated_in_ms;
        self.trial_mut(|p| {
            p.trial_mut().map(|t| {
                t.calculate_in(step_ms);
                t.advance(went_ms)
            })
        });
        self.read_plc();
        self.read_simulation();
    }

    /// Reads again what the tiles, the ribbon and the panel show, where something moved.
    fn read_simulation(&mut self) {
        let serial = self.simulation.serial;
        let was = self.simulation.now.moved;
        // Of a test that runs only what is new: a long one has very many steps.
        let is_followed = self.simulation.script.at.is_some() && self.simulation.script.outcome.is_some();
        let done = if is_followed { self.simulation.script.done } else { 0 };
        let read = self.trial(|p, t| {
            let moved = Some((serial, t.moved()));
            let news = (moved != was).then(|| {
                let outcome = t.outcome().filter(|_| !(is_followed && t.is_testing())).cloned();
                (bar::Said::of(p, t), [t.is_faulty(), t.is_forcing()], outcome, t.results_since(done).to_vec())
            });
            (moved, t.is_running, t.run().now_ms(), t.is_testing(), t.lags(), news)
        });
        let Some((moved, is_running, ms, is_testing, lags, news)) = read else { return };
        let is_over = self.simulation.now.is_testing && !is_testing;
        if is_over {
            // What was refused for the test's sake is possible again.
            let refusal = &mut self.shell.tools.intent.refusal;
            refusal.take_if(|r| r.why == words::not_done(&NotDone::TestRuns));
        }
        let now = &mut self.simulation.now;
        (now.moved, now.is_running, now.ms, now.is_testing, now.lags) = (moved, is_running, ms, is_testing, lags);
        if let Some((said, [is_faulty, is_forcing], outcome, new)) = news {
            (now.is_faulty, now.is_forcing) = (is_faulty, is_forcing);
            self.simulation.script.at = said.test.as_ref().and_then(bar::TestSaid::at);
            self.simulation.bar.said = said;
            // That of a test that ran before stays with the trial, and is not of the one that is open now.
            if outcome.is_some() && (is_testing || is_over) {
                self.simulation.script.outcome = outcome;
            }
            self.simulation.script.go_on(done, new);
        }
        self.read_lists();
        self.read_check();
        let rows = self.simulation_view().graph;
        self.follow_graph(serial, &rows);
        if is_over {
            self.note_page_test();
        }
    }

    /// While Simulation is shown a click on the page works the circuit: every object is left out of what the page view picks.
    fn simulation_picks_nothing(&mut self, here: bool) {
        if !here {
            if self.simulation.left_out.take().is_some() {
                self.cad.session.left_out.clear();
                self.shell.filtered = None;
            }
            return;
        }
        let of = self.cad.session.state().ok().map(|st| (st.uid, st.revision));
        if self.simulation.left_out == of {
            return;
        }
        self.cad.session.left_out = self.cad.session.doc().map(|d| d.model.iter().map(|e| e.handle).collect()).unwrap_or_default();
        self.cad.session.set_selection(Vec::new());
        self.cad.canvas.hover = None;
        self.simulation.left_out = of;
    }

    /// What a person keeps for the trials of this project.
    pub(crate) fn simulation_view(&mut self) -> lists::View {
        let Some(key) = self.project_key() else { return lists::View::default() };
        self.shell.views.projects.get(&key).map(|v| v.simulation.clone()).unwrap_or_default()
    }

    pub(crate) fn keep_simulation_view(&mut self, change: impl FnOnce(&mut lists::View)) {
        if let Some(key) = self.project_key() {
            change(&mut self.shell.views.projects.entry(key).or_default().simulation);
        }
    }

    /// Begins to try the circuit as it is drawn, set up as the project's settings have it. What these do not say of the supply and of devices
    /// is as the test that is open has it.
    pub(crate) fn start_simulation(&mut self, is_running: bool) {
        let settings = self.simulation_view().setup;
        let test = &self.simulation.script.script().setup;
        let kinds = kinds_over(&settings.kinds, &test.kinds);
        let setup = Setup { supply: settings.supply.or(test.supply), kinds, ..settings };
        self.start_simulation_with(is_running, &setup);
        self.feed_at_once(is_running, setup);
        self.join_plc();
    }

    /// Where nothing feeds the lines of the drawing and no supply was given: begins again with the supply used last, else with the first
    /// usual one that suits the lines. Where none does a row over the page asks. The usual ones are ISO's, so they are for a project that
    /// stands on it.
    fn feed_at_once(&mut self, is_running: bool, setup: Setup) {
        let is_fed = setup.supply.is_some() || self.simulation.bar.said.unfed.is_empty();
        if is_fed || !self.simulation.is_on {
            return;
        }
        let Some(unfed) = self.trial(|_, t| t.read().unfed.clone()) else { return };
        let last = self.shell.state.simulated_supply.clone();
        let usual = ecad_electrical::wires::incoming::for_a_trial();
        let on_iso = self.read_doc(ecad_model::Document::stands_on_iso).unwrap_or(true);
        let tried = std::iter::once(last.as_str()).filter(|last| on_iso || usual.first().is_none_or(|first| first != last));
        for typed in tried.chain(usual.iter().filter(|_| on_iso).map(String::as_str)) {
            let Ok(supply) = ecad_electrical::devices::supply::read(typed) else { continue };
            let with = Setup { supply: Some(supply), ..setup.clone() };
            self.start_simulation_with(is_running, &with);
            if self.trial(|p, t| suits(p, t, &unfed, supply)) == Some(true) {
                return;
            }
        }
        self.start_simulation_with(is_running, &setup);
    }

    /// Begins to try the circuit with `setup`. It is not kept for the next time.
    fn start_simulation_with(&mut self, is_running: bool, setup: &Setup) {
        let (shows, speed, step_ms) = (self.simulation.shows, self.simulation.speed, self.simulation.step_ms);
        let begun = self.trial_mut(|p| {
            p.start_trial_with(setup).map(|t| {
                t.is_running = is_running;
                t.shows = shows;
                t.set_speed(speed);
                t.step_ms = step_ms;
            })
        });
        match begun {
            Some(Ok(())) => {
                self.forget_simulation();
                self.simulation.is_on = true;
                self.simulation.supply = setup.supply;
                self.simulation.kinds.clone_from(&setup.kinds);
                self.simulation.began = self.simulation_view().setup;
                self.simulation.serial += 1;
                // What the last one did makes room for this one.
                self.simulation.graph.over = None;
                self.simulation.bar.dead = self.trial(bar::dead).unwrap_or_default();
                self.read_simulation();
                self.check_script();
            }
            Some(Err(why)) => self.refuse(crate::text::label(NAME), words::not_begun(&why), None),
            None => {}
        }
    }

    /// Ends the trial. What the graph has of it stays until the next one begins.
    pub(crate) fn stop_simulation(&mut self) {
        if self.simulation.now.is_testing {
            self.stop_test();
        }
        let rows = self.simulation_view().graph;
        if let Some(over) = self.trial(|_, t| t.recorded(&rows)) {
            self.simulation.graph.over = over;
        }
        self.want_no_plc();
        self.trial_mut(Project::stop_trial);
        self.forget_simulation();
    }

    /// Drops what was kept of a trial that is no more.
    fn forget_simulation(&mut self) {
        let was = *std::mem::take(&mut self.simulation);
        *self.simulation = Simulation {
            serial: was.serial,
            shows: was.shows,
            speed: was.speed,
            step_ms: was.step_ms,
            left_out: was.left_out,
            today: was.today,
            panel: was.panel,
            script: script::Editor { at: None, ..was.script },
            graph: was.graph,
            check: check::Check { of: None, ..was.check },
            manage: was.manage,
            giving: was.giving,
            ..Default::default()
        };
        self.simulation.bar.supply = was.bar.supply;
        *self.plc_link = std::mem::take(&mut *self.plc_link).without_trial();
    }

    /// Escape in Simulation: closes what is open over the page, then ends cutting. Whether it did something.
    pub(crate) fn simulation_escape(&mut self) -> bool {
        let editor = &mut self.simulation.script;
        if editor.picker.take().is_some() || self.simulation.mouse.close_box() || editor.slot.take().is_some() {
            return true;
        }
        !self.manage_shown() && (self.simulation.mouse.close() || std::mem::take(&mut self.simulation.is_cutting))
    }

    /// The page of the trial, over the page drawn: what it shows, the mouse, and the tiles above it.
    pub(crate) fn simulation_page(&mut self, ui: &mut egui::Ui, page_rect: Option<Rect>) {
        if !self.simulation_shown() {
            return;
        }
        // The page view took the press for a selection of its own.
        self.cad.session.pending_window = None;
        if self.manage_shown() {
            // The trial goes on, or stands as it was.
            self.release_held(ui.ctx());
            if self.simulation.is_on && (self.simulation.now.is_running || self.is_plc_live()) {
                ui.ctx().request_repaint_after(if self.is_fast() { MOVING } else { TICKING });
            }
            return;
        }
        self.go_where_manage_leads();
        let is_slider = self.slide(ui, page_rect);
        self.simulation_mouse(ui, page_rect, is_slider);
        self.release_held(ui.ctx());
        self.outline_at_rest(ui, page_rect);
        let moves = self.paint_simulation(ui, page_rect);
        self.simulation_line(ui);
        self.show_blocks(ui.ctx());
        self.simulation_graph(ui);
        if !self.simulation.is_on {
            return;
        }
        let is_wrong = !self.simulation.bar.said.troubles.is_empty();
        if self.simulation.now.is_running {
            // A fast one, and a test, have something new in every picture.
            let is_quick = moves || self.simulation.graph.is_on || self.simulation.now.is_testing || self.is_fast();
            ui.ctx().request_repaint_after(if is_quick { MOVING } else { TICKING });
        } else if is_wrong {
            ui.ctx().request_repaint_after(FLASHING);
        } else if self.is_plc_live() {
            // How the link stands goes on.
            ui.ctx().request_repaint_after(TICKING);
        }
    }

    /// Whether it is to go faster than real time. More of it passes from one picture to the next then, and too much at once would be dropped.
    fn is_fast(&self) -> bool {
        self.plc_link.matched_speed().unwrap_or(self.simulation.speed) > 1.0
    }

    /// Lets go of what is held, once the button is up and the press has lasted.
    fn release_held(&mut self, ctx: &egui::Context) {
        let is_down = ctx.input(|i| i.pointer.primary_down() && i.focused);
        let Some(held) = &mut self.simulation.held else { return };
        held.released |= !is_down;
        let due = held.released && self.simulation.now.ms >= held.since_ms + PRESS_MS;
        if due {
            self.simulate_let_go();
            self.read_simulation();
        }
    }

    /// While nothing runs: marks the device whose list is open.
    fn outline_at_rest(&mut self, ui: &egui::Ui, page_rect: Option<Rect>) {
        let (Some(page_rect), Some(rect), Some(xf), false) = (page_rect, self.cad.canvas.rect, self.cad.canvas.xf, self.simulation.is_on) else {
            return;
        };
        let at = self.simulation.rest.as_ref().and_then(|(.., on)| self.simulation.mouse.on_symbol(&on.picture));
        if let Some(at) = at {
            paint::outline(&ui.painter_at(rect.intersect(page_rect)), &xf, ecad_widgets::SHELL.page, &at);
        }
    }

    /// Paints the trial on the page. Whether something moves there.
    fn paint_simulation(&mut self, ui: &egui::Ui, page_rect: Option<Rect>) -> bool {
        let (Some(page_rect), Some(page), true) = (page_rect, self.panel.active, self.simulation.is_on) else { return false };
        let (Some(rect), Some(xf)) = (self.cad.canvas.rect, self.cad.canvas.xf) else { return false };
        let Some(Some(picture)) = self.trial_mut(|p| p.trial_picture(page)) else { return false };
        if self.simulation.looks.as_ref().is_none_or(|(of, _)| *of != (self.simulation.serial, page)) {
            let read = self.trial(|p, t| looks::looks(p.ledger.document(), t.read(), page)).unwrap_or_default();
            self.simulation.looks = Some(((self.simulation.serial, page), read));
        }
        let sheet = ecad_widgets::SHELL.page;
        let key = (self.simulation.serial, sheet.word);
        if self.simulation.colours.as_ref().is_none_or(|(k, _)| *k != key) {
            let of = self.trial(|p, _| scene::colours(&p.trial_lines(), &p.trial_colours(sheet), sheet)).unwrap_or_default();
            self.simulation.colours = Some((key, of));
        }
        let font = paint::note_font(ui.ctx(), xf.scale);
        let measure = |text: &str| {
            let size = ui.painter().layout_no_wrap(text.to_string(), font.clone(), egui::Color32::PLACEHOLDER).size() + 2.0 * paint::NOTE_PAD;
            [f64::from(size.x) / xf.scale, f64::from(size.y) / xf.scale]
        };
        let shows = self.simulation.shows;
        let is_near = slider::fits(xf.scale);
        let read = |t: &Trial| (scene::beside(t, &picture.symbols), if is_near { slider::handles(t, &picture.symbols) } else { Vec::new() });
        let (beside, handles) = self.trial(|_, t| read(t)).unwrap_or_default();
        let plc = self.plc_link.on_page(&picture.symbols, ui.painter(), xf.scale);
        let Ok(st) = self.cad.session.state() else { return false };
        let given = scene::Given {
            page,
            drawing: (&st.doc, st.uid, st.revision),
            picture: &picture,
            beside: &beside,
            handles: &handles,
            plc: &plc,
            colours: self.simulation.colours.as_ref().map(|(_, c)| c).unwrap_or(&NO_COLOURS),
            sheet,
            potentials: shows.potentials,
            figures: shows.figures,
            scale: xf.scale,
            measure: &measure,
        };
        let Some((_, looks)) = &self.simulation.looks else { return false };
        let made = scene::Scene::of(self.simulation.scene.take(), &given);
        let painter = ui.painter_at(rect.intersect(page_rect));
        let now = paint::Moment { circuit_ms: self.simulation.now.ms, window_s: ui.ctx().input(|i| i.time), flow: shows.flow };
        paint::paint(&painter, &xf, sheet, &made, (&picture, looks), (now, &self.simulation.mouse.hands));
        crate::plc_link::marks::paint(&painter, &xf, sheet, &made.plc);
        if let Some(at) = self.simulation.mouse.on_symbol(&picture) {
            paint::outline(&painter, &xf, sheet, &at);
        }
        let flows = shows.flow && made.live.iter().any(|l| l.flow.is_some());
        let turns = picture.symbols.iter().any(|s| matches!(s.state, State::Turning { .. }) || s.flashes || s.state == State::Jammed);
        self.simulation.scene = Some(made);
        flows || turns
    }

    /// Goes to where `place` says `what` is drawn: its page, and there only as far as it is out of sight.
    pub(crate) fn go_to_simulated(&mut self, place: Option<(PageId, ecad_model::Pt)>) {
        let Some((page, at)) = place else { return };
        let is_here = self.panel.active == Some(page);
        let sight = self.shell.slots.map(|s| s.clear());
        let seen =
            is_here && self.cad.canvas.xf.is_some_and(|xf| sight.is_some_and(|r| r.contains(xf.to_screen(ecad_canvas::geom::Vec2::new(at.x, at.y)))));
        if !seen {
            self.goto_place(page, at);
        }
        self.trial_mut(|p| p.display.goto_ring = Some((page, at, ecad_electrical::checks::Severity::Note)));
    }

    pub(crate) fn go_to_thing(&mut self, thing: Thing) {
        let near = self.panel.active;
        let place = self.circuit(|p, t| p.trial_place(t, thing, near)).flatten();
        self.go_to_simulated(place);
    }
}

static NO_COLOURS: BTreeMap<PotentialId, Color> = BTreeMap::new();

/// Whether `supply` is of the sort that the lines `unfed` are drawn for, as the trial it was given to has them: three phases for two lines
/// or more, one phase for one, and DC where they have a return and no neutral.
fn suits(p: &Project, t: &Trial, unfed: &[PotentialId], supply: Supply) -> bool {
    let table = &p.ledger.document().settings().wiring.potentials;
    let kind = |id: PotentialId| table.iter().find(|p| p.id == id).and_then(|p| p.kind);
    let mut fed = t.run().circuit().mains.iter().filter(|m| m.lines.iter().any(|l| unfed.contains(&l.potential))).peekable();
    fed.peek().is_some()
        && fed.all(|m| {
            let is_dc = m.lines.iter().any(|l| kind(l.potential) == Some(PotentialKind::Dc0V));
            let lines = m.lines.iter().filter(|l| kind(l.potential).is_none_or(PotentialKind::feeds));
            match supply {
                Supply::Ac3 { .. } => !is_dc && lines.count() > 1,
                Supply::Ac1 { .. } => !is_dc && lines.count() == 1,
                Supply::Dc { .. } => is_dc,
            }
        })
}

/// `own`, and those of `under` for what `own` does not speak of.
fn kinds_over(own: &[GivenKind], under: &[GivenKind]) -> Vec<GivenKind> {
    let more = under.iter().filter(|given| !own.iter().any(|o| o.of.is(&given.of)));
    own.iter().chain(more).cloned().collect()
}
