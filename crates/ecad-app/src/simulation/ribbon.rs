//! What the buttons of Simulation do, when they can, and the lists under **Speed** and **Supply lost**.

use ecad_engine::simulation::{STEP_MS, Shows, Trial};
use ecad_text_macros::tr;
use eframe::egui::{self, Rect};

use super::words;
use crate::commands::ribbon::{PlcLinkRun, Run, ShellRun, SimulationRun};
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;

const SUPPLY_LOST: Run = Run::Shell(ShellRun::Simulation(SimulationRun::SupplyLost));
const SPEED: Run = Run::Shell(ShellRun::Simulation(SimulationRun::Speed));
const CONNECT: Run = Run::Shell(ShellRun::Simulation(SimulationRun::Plc(PlcLinkRun::Connect)));
/// How many times as fast as real time the circuit can go.
pub(super) const SPEEDS: [f64; 4] = [0.1, 0.5, 1.0, 10.0];

impl App {
    /// Whether a button of the ribbon can run now, and why not.
    pub(crate) fn simulation_run_enabled(&self, run: SimulationRun) -> Result<(), Greyed> {
        let on = || if self.simulation.is_on { Ok(()) } else { Err(Greyed::from(tr!("simulation.press_run_first"))) };
        // While a test works the circuit a person does not.
        let by_hand =
            || on().and_then(|()| if self.simulation.now.is_testing { Err(Greyed::from(tr!("simulation.script.is_running"))) } else { Ok(()) });
        match run {
            SimulationRun::Run
            | SimulationRun::Step
            | SimulationRun::Speed
            | SimulationRun::Flow
            | SimulationRun::Potentials
            | SimulationRun::Figures
            | SimulationRun::Graph => Ok(()),
            SimulationRun::NewTest
            | SimulationRun::CopyTest
            | SimulationRun::DeleteTest
            | SimulationRun::RunTest
            | SimulationRun::RunAll
            | SimulationRun::LoadTests
            | SimulationRun::SaveTest
            | SimulationRun::SaveAll
            | SimulationRun::AddToProject
            | SimulationRun::TakeOut
            | SimulationRun::ExportTests
            | SimulationRun::SaveResult => self.test_run_enabled(run),
            SimulationRun::Pause | SimulationRun::Reset | SimulationRun::Stop => on(),
            SimulationRun::Cut | SimulationRun::SupplyLost | SimulationRun::AllOn | SimulationRun::AllOff => by_hand(),
            SimulationRun::MendAll => {
                by_hand().and_then(|()| if self.simulation.now.is_faulty { Ok(()) } else { Err(Greyed::from(tr!("simulation.nothing_to_mend"))) })
            }
            SimulationRun::ReleaseAll => {
                let is_forcing = self.simulation.now.is_forcing;
                by_hand().and_then(|()| if is_forcing { Ok(()) } else { Err(Greyed::from(tr!("simulation.nothing_forced"))) })
            }
            SimulationRun::Plc(run) => self.plc_run_enabled(run),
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
            SimulationRun::Speed => s.speeds || s.speed != 1.0 || s.plc.matched_speed().is_some(),
            SimulationRun::Flow => s.shows.flow,
            SimulationRun::Potentials => s.shows.potentials,
            SimulationRun::Figures => s.shows.figures,
            SimulationRun::Graph => s.graph.is_on,
            SimulationRun::RunAll => s.manage.batch.is_some(),
            SimulationRun::ExportTests => s.manage.export.is_waiting(),
            SimulationRun::Plc(run) => self.plc_run_lit(run),
            SimulationRun::Step
            | SimulationRun::Reset
            | SimulationRun::Stop
            | SimulationRun::AllOn
            | SimulationRun::AllOff
            | SimulationRun::MendAll
            | SimulationRun::ReleaseAll
            | SimulationRun::NewTest
            | SimulationRun::CopyTest
            | SimulationRun::DeleteTest
            | SimulationRun::RunTest
            | SimulationRun::LoadTests
            | SimulationRun::SaveTest
            | SimulationRun::SaveAll
            | SimulationRun::AddToProject
            | SimulationRun::TakeOut
            | SimulationRun::SaveResult => false,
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
            SimulationRun::AllOn | SimulationRun::AllOff => {
                let is_on = run == SimulationRun::AllOn;
                self.trial_mut(|p| p.trial_mut().map(|t| t.switch_all(is_on)));
            }
            SimulationRun::SupplyLost => self.simulation.sources = true,
            SimulationRun::Speed => self.simulation.speeds = true,
            SimulationRun::MendAll => _ = self.trial_mut(|p| p.trial_mut().map(Trial::mend_all)),
            SimulationRun::ReleaseAll => _ = self.trial_mut(|p| p.trial_mut().map(Trial::release_all)),
            SimulationRun::Plc(run) => self.run_of_plc(run),
            SimulationRun::Flow => self.show_simulated(|s| s.flow = !s.flow),
            SimulationRun::Potentials => self.show_simulated(|s| s.potentials = !s.potentials),
            SimulationRun::Figures => self.show_simulated(|s| s.figures = !s.figures),
            SimulationRun::Graph => self.simulation.graph.is_on = !self.simulation.graph.is_on,
            SimulationRun::NewTest
            | SimulationRun::CopyTest
            | SimulationRun::DeleteTest
            | SimulationRun::RunTest
            | SimulationRun::RunAll
            | SimulationRun::LoadTests
            | SimulationRun::SaveTest
            | SimulationRun::SaveAll
            | SimulationRun::AddToProject
            | SimulationRun::TakeOut
            | SimulationRun::ExportTests
            | SimulationRun::SaveResult => self.run_of_tests(run),
        }
        self.read_simulation();
    }

    /// Changes what is shown on the page, for this project from now on.
    pub(super) fn show_simulated(&mut self, change: impl FnOnce(&mut Shows)) {
        change(&mut self.simulation.shows);
        let shows = self.simulation.shows;
        self.trial_mut(|p| p.trial_mut().map(|t| t.shows = shows));
        self.keep_simulation_view(|v| v.shows = Some(shows).filter(|s| *s != Shows::default()));
    }

    /// Whether the list under the button that does `run` is open.
    pub(crate) fn simulation_list_open(&self, run: Run) -> bool {
        match run {
            SUPPLY_LOST => self.simulation.sources,
            SPEED => self.simulation.speeds,
            _ => false,
        }
    }

    /// The list under the button that does `run`, at `under`, while it is open.
    pub(crate) fn simulation_popup(&mut self, ui: &egui::Ui, run: Run, under: Rect) {
        match run {
            SUPPLY_LOST => self.sources_popup(ui, under),
            SPEED => self.speeds_popup(ui, under),
            CONNECT => self.connect_leads_to_setup(ui, under),
            _ => {}
        }
    }

    /// What stands on the button that does `run` in place of its name: on **Speed** how fast the circuit goes with the PLC.
    pub(crate) fn simulation_label(&self, run: Run) -> Option<String> {
        let speed = self.simulation.plc.matched_speed().filter(|_| run == SPEED)?;
        Some(words::speed((speed * 100.0).round() / 100.0))
    }

    fn speeds_popup(&mut self, ui: &egui::Ui, under: Rect) {
        if !self.simulation.speeds {
            return;
        }
        let mut set = None;
        egui::Popup::new(egui::Id::unique("ecad.simulation.speeds"), ui.ctx().clone(), under, ui.layer_id())
            .kind(egui::PopupKind::Menu)
            .open_bool(&mut self.simulation.speeds)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ecad_widgets::prim::caption(ui, tr!("simulation.speed_how"));
                for speed in SPEEDS {
                    let is_set = self.simulation.speed == speed && self.simulation.plc.matched_speed().is_none();
                    if ecad_widgets::prim::Radio::new(is_set, &words::speed(speed)).show(ui).clicked() {
                        set = Some(speed);
                    }
                }
            });
        if let Some(speed) = set {
            self.set_simulation_speed(speed);
        }
        if set.is_some() || crate::shell::keys::escape_pressed(ui.ctx()) {
            self.simulation.speeds = false;
        }
    }

    /// Has the circuit go this many times as fast as real time.
    /// It goes with the PLC no more.
    pub fn set_simulation_speed(&mut self, speed: f64) {
        self.simulation.speed = speed;
        self.trial_mut(|p| {
            p.trial_mut().map(|t| {
                t.set_speed(speed);
                t.match_plc_speed(false);
            })
        });
        self.keep_simulation_view(|v| v.speed = Some(speed).filter(|s| *s != 1.0));
    }

    /// Has a single step of the circuit take `ms`.
    pub(super) fn set_simulation_step(&mut self, ms: u32) {
        self.simulation.step_ms = ms;
        self.trial_mut(|p| p.trial_mut().map(|t| t.step_ms = ms));
        self.keep_simulation_view(|v| v.step_ms = Some(ms).filter(|ms| *ms != STEP_MS));
    }

    /// Each supply with a tick while it is there, under the button at `under` while the list is open.
    fn sources_popup(&mut self, ui: &egui::Ui, under: Rect) {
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
}
