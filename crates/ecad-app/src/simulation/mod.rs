//! The **Simulation** workspace, **Live**: the project's pages with the circuit working on them. The trial itself is the engine's
//! ([`ecad_engine::simulation`]); here is what a person sees of it and does to it.
//!
//! # Semantics
//! - Entering the workspace starts nothing: **Run** does. Leaving it, closing the project or **Stop** ends the trial, and nothing of it
//!   stays. While there is one the engine refuses every change of the project.
//! - It paints over the page ([`paint`], from a [`scene`] made once for each picture) and takes the mouse there ([`mouse`]): nothing is
//!   selected and nothing is drawn.
//! - The line over the page ([`bar`]) says what goes on; the right panel ([`panel`]) has **Operate** and **Watch** ([`lists`]).
//! - It repaints only while something moves, at most 30 times a second; a running circuit with nothing moving on the page ten times, for
//!   its clock.
//! - What it shows, its lists and the supply a person gave are the window's own, never the project's.

pub(crate) mod bar;
pub mod lists;
pub(crate) mod looks;
pub(crate) mod mouse;
pub(crate) mod paint;
pub(crate) mod panel;
pub(crate) mod scene;
pub(crate) mod words;

use std::collections::BTreeMap;
use std::time::Duration;

use ecad_electrical::circuits::simulation::model::Thing;
use ecad_electrical::circuits::simulation::read::Assumed;
use ecad_electrical::circuits::simulation::run::{Act, State};
use ecad_engine::Project;
use ecad_engine::simulation::{Shows, Trial};
use ecad_model::palette::Color;
use ecad_model::{PageId, PotentialId};
use ecad_text_macros::tr;
use eframe::egui::{self, Rect};

use crate::commands::ribbon::SimulationRun;
use crate::shell::Workspace;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;

/// The supply offered before a person has given one.
pub(crate) const FIRST_SUPPLY: &str = "400/230 V 3~ 50 Hz";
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
#[derive(Default)]
pub struct Simulation {
    /// A trial was begun here and is there still.
    is_on: bool,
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
    pub(crate) sources: bool,
    pub(crate) mouse: mouse::Mouse,
    pub(crate) bar: bar::Bar,
    pub(crate) panel: panel::Panel,
    lists: lists::Lists,
    scene: Option<scene::Scene>,
    /// What the symbols of the page shown look like, and the trial and the page they are for.
    looks: Option<((u64, PageId), looks::Looks)>,
    /// The colour of each potential, and the trial and the sheet they are for.
    colours: Option<((u64, &'static str), BTreeMap<PotentialId, Color>)>,
    /// The drawing whose objects are left out of every pick.
    left_out: Option<(u64, u64)>,
    now: Now,
}

impl std::fmt::Debug for Simulation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("simulation").field("is_on", &self.is_on).field("is_cutting", &self.is_cutting).finish_non_exhaustive()
    }
}

/// How the trial stands in this frame.
#[derive(Debug, Clone, Default)]
struct Now {
    moved: Option<(u64, u64)>,
    is_running: bool,
    ms: u64,
    is_faulty: bool,
}

impl App {
    /// Whether Simulation shows a page, so that the page's own picking and tools rest.
    pub(crate) fn simulation_shown(&self) -> bool {
        self.shell.state.workspace == Workspace::Simulation
    }

    /// Whether a circuit is being tried.
    pub fn is_simulating(&self) -> bool {
        self.simulation.is_on
    }

    /// Reads the project and its trial. `None`: there is none.
    pub(crate) fn trial<R>(&mut self, f: impl FnOnce(&Project, &Trial) -> R) -> Option<R> {
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| p.trial().map(|t| f(p, t))).ok()?
    }

    /// Works the trial of the project. It is what the window shows, never the design.
    pub(crate) fn trial_mut<R>(&mut self, f: impl FnOnce(&mut Project) -> R) -> Option<R> {
        let p = self.project.clone()?;
        p.configure(&mut self.cad.session, f).ok()
    }

    /// Does something to the circuit, on the page shown.
    pub(crate) fn simulate_act(&mut self, act: Act) {
        let page = self.panel.active;
        let done = self.trial_mut(|p| p.trial_mut().map(|t| t.act_on(act, page)));
        if let Some(Some(Err(why))) = done {
            self.refuse(crate::text::label(NAME), why.to_string(), None);
        }
    }

    /// Holds `thing` by `press` until the button of the mouse comes up; a `tap` lets go by itself.
    pub(crate) fn simulate_hold(&mut self, thing: Thing, press: Act, let_go: Act, tap: bool) {
        self.simulate_let_go();
        self.simulate_act(press);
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
            return;
        }
        let there = self.trial(|_, _| ()).is_some();
        if self.simulation.is_on && !there {
            // The project ended it: another state of it is shown, or another project.
            self.forget_simulation();
        }
        if !self.simulation.is_on {
            return;
        }
        let window_s = ctx.input(|i| i.time);
        let went_ms = self.simulation.at.replace(window_s).map_or(0.0, |was| (window_s - was) * 1000.0);
        self.trial_mut(|p| p.trial_mut().map(|t| t.advance(went_ms)));
        self.read_simulation();
    }

    /// Reads again what the line, the ribbon and the panel show, where something moved.
    fn read_simulation(&mut self) {
        let serial = self.simulation.serial;
        let was = self.simulation.now.moved;
        let read = self.trial(|p, t| {
            let moved = Some((serial, t.moved()));
            let news = (moved != was).then(|| (bar::Said::of(p, t), t.is_faulty()));
            (moved, t.is_running, t.run().now_ms(), news)
        });
        let Some((moved, is_running, ms, news)) = read else { return };
        let now = &mut self.simulation.now;
        (now.moved, now.is_running, now.ms) = (moved, is_running, ms);
        if let Some((said, is_faulty)) = news {
            now.is_faulty = is_faulty;
            self.simulation.bar.said = said;
        }
        let (page, view) = (self.panel.active, self.simulation_view());
        let mut lists = std::mem::take(&mut self.simulation.lists);
        self.trial_mut(|p| lists.refresh(p, serial, page, &view));
        self.simulation.lists = lists;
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

    /// Begins to try the circuit as it is drawn, with the supply a person gave for it.
    fn start_simulation(&mut self, is_running: bool) {
        let typed = self.simulation_view().supply;
        let incoming = typed.and_then(|s| ecad_electrical::devices::supply::read(&s).ok());
        let shows = self.simulation.shows;
        let begun = self.trial_mut(|p| {
            p.start_trial_with(&Assumed { incoming }).map(|t| {
                t.is_running = is_running;
                t.shows = shows;
            })
        });
        match begun {
            Some(Ok(())) => {
                self.forget_simulation();
                self.simulation.is_on = true;
                self.simulation.serial += 1;
                self.read_simulation();
            }
            Some(Err(why)) => self.refuse(crate::text::label(NAME), why.to_string(), None),
            None => {}
        }
    }

    /// Ends the trial.
    pub(crate) fn stop_simulation(&mut self) {
        self.trial_mut(Project::stop_trial);
        self.forget_simulation();
    }

    /// Drops what was kept of a trial that is no more.
    fn forget_simulation(&mut self) {
        let was = std::mem::take(&mut self.simulation);
        self.simulation = Simulation { serial: was.serial, shows: was.shows, left_out: was.left_out, panel: was.panel, ..Default::default() };
        self.simulation.bar.supply = was.bar.supply;
    }

    /// Whether a button of the ribbon can run now, and why not.
    pub(crate) fn simulation_run_enabled(&self, run: SimulationRun) -> Result<(), Greyed> {
        let on = || if self.simulation.is_on { Ok(()) } else { Err(Greyed::from(tr!("simulation.press_run_first"))) };
        match run {
            SimulationRun::Run | SimulationRun::Step | SimulationRun::Flow | SimulationRun::Potentials | SimulationRun::Figures => Ok(()),
            SimulationRun::Pause | SimulationRun::Reset | SimulationRun::Stop | SimulationRun::Cut | SimulationRun::SupplyLost => on(),
            SimulationRun::MendAll => {
                on().and_then(|()| if self.simulation.now.is_faulty { Ok(()) } else { Err(Greyed::from(tr!("simulation.nothing_to_mend"))) })
            }
        }
    }

    /// Whether a button of the ribbon is lit.
    pub(crate) fn simulation_run_lit(&self, run: SimulationRun) -> bool {
        let s = &self.simulation;
        match run {
            SimulationRun::Run => s.is_on && s.now.is_running,
            SimulationRun::Pause => s.is_on && !s.now.is_running,
            SimulationRun::Cut => s.is_cutting,
            SimulationRun::SupplyLost => s.sources || s.bar.said.sources.iter().any(|(_, _, there)| !there),
            SimulationRun::Flow => s.shows.flow,
            SimulationRun::Potentials => s.shows.potentials,
            SimulationRun::Figures => s.shows.figures,
            SimulationRun::Step | SimulationRun::Reset | SimulationRun::Stop | SimulationRun::MendAll => false,
        }
    }

    /// Runs a button of the ribbon.
    pub fn simulation_run(&mut self, run: SimulationRun) {
        let is_on = self.simulation.is_on;
        match run {
            SimulationRun::Run | SimulationRun::Pause if is_on => {
                let is_running = run == SimulationRun::Run;
                self.trial_mut(|p| p.trial_mut().map(|t| t.is_running = is_running));
            }
            SimulationRun::Run => self.start_simulation(true),
            SimulationRun::Step => {
                if !is_on {
                    self.start_simulation(false);
                }
                self.trial_mut(|p| p.trial_mut().map(Trial::step));
            }
            SimulationRun::Reset => {
                self.simulation.held = None;
                self.trial_mut(|p| p.trial_mut().map(Trial::reset));
            }
            SimulationRun::Stop => self.stop_simulation(),
            SimulationRun::Pause => {}
            SimulationRun::Cut => self.simulation.is_cutting = is_on && !self.simulation.is_cutting,
            SimulationRun::SupplyLost => self.simulation.sources = true,
            SimulationRun::MendAll => _ = self.trial_mut(|p| p.trial_mut().map(Trial::mend_all)),
            SimulationRun::Flow | SimulationRun::Potentials | SimulationRun::Figures => {
                let shows = &mut self.simulation.shows;
                match run {
                    SimulationRun::Flow => shows.flow = !shows.flow,
                    SimulationRun::Potentials => shows.potentials = !shows.potentials,
                    _ => shows.figures = !shows.figures,
                }
                let shows = *shows;
                self.trial_mut(|p| p.trial_mut().map(|t| t.shows = shows));
            }
        }
        self.read_simulation();
    }

    /// Each supply with a tick while it is there, under the button at `under` while the list is open.
    pub(crate) fn sources_popup(&mut self, ui: &egui::Ui, under: Rect) {
        if !self.simulation.sources {
            return;
        }
        let sources = self.simulation.bar.said.sources.clone();
        let mut set = None;
        egui::Popup::new(egui::Id::unique("ecad.simulation.sources"), ui.ctx().clone(), under, ui.layer_id())
            .kind(egui::PopupKind::Menu)
            .open_bool(&mut self.simulation.sources)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ecad_widgets::prim::caption(ui, tr!("simulation.supplies"));
                for (thing, name, there) in &sources {
                    let mut lost = !there;
                    let words = tr!("simulation.supply_lost", name = name.clone());
                    if ecad_widgets::prim::Checkbox::new(&mut lost, &words).show(ui).changed() {
                        set = Some((*thing, lost));
                    }
                }
                if sources.is_empty() {
                    ecad_widgets::prim::body(ui, tr!("simulation.no_supplies"), true);
                }
            });
        if crate::shell::keys::escape_pressed(ui.ctx()) {
            self.simulation.sources = false;
        }
        if let Some((thing, lost)) = set {
            self.trial_mut(|p| p.trial_mut().map(|t| t.lose(thing, lost)));
            self.read_simulation();
        }
    }

    /// Escape in Simulation: closes what is open over the page, then ends cutting. Whether it did something.
    pub(crate) fn simulation_escape(&mut self) -> bool {
        self.simulation.mouse.close() || std::mem::take(&mut self.simulation.is_cutting)
    }

    /// The page of the trial, over the page drawn: what it shows, the mouse, and the line above it.
    pub(crate) fn simulation_page(&mut self, ui: &mut egui::Ui, page_rect: Option<Rect>) {
        if !self.simulation_shown() {
            return;
        }
        // The page view took the press for a selection of its own.
        self.cad.session.pending_window = None;
        if self.simulation.is_on {
            self.simulation_mouse(ui, page_rect);
            self.release_held(ui.ctx());
        }
        let moves = self.paint_simulation(ui, page_rect);
        self.simulation_line(ui);
        if !self.simulation.is_on {
            return;
        }
        let is_wrong = !self.simulation.bar.said.troubles.is_empty();
        if self.simulation.now.is_running {
            ui.ctx().request_repaint_after(if moves { MOVING } else { TICKING });
        } else if is_wrong {
            ui.ctx().request_repaint_after(FLASHING);
        }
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
        let Ok(st) = self.cad.session.state() else { return false };
        let font = paint::note_font(ui.ctx(), xf.scale);
        let measure = |text: &str| {
            let size = ui.painter().layout_no_wrap(text.to_string(), font.clone(), egui::Color32::PLACEHOLDER).size() + 2.0 * paint::NOTE_PAD;
            [f64::from(size.x) / xf.scale, f64::from(size.y) / xf.scale]
        };
        let shows = self.simulation.shows;
        let given = scene::Given {
            page,
            drawing: (&st.doc, st.uid, st.revision),
            picture: &picture,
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
        if let Some(at) = self.simulation.mouse.on_symbol(&picture) {
            paint::outline(&painter, &xf, sheet, &at);
        }
        paint::paint(&painter, &xf, sheet, &made, (&picture, looks), now);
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
        let place = self.trial(|p, _| p.trial_place(thing, near)).flatten();
        self.go_to_simulated(place);
    }
}

static NO_COLOURS: BTreeMap<PotentialId, Color> = BTreeMap::new();
