//! The **PLC link**: the trial joined to a person's own PLC program, by the names of its variables. The joining is the engine's
//! ([`ecad_engine::simulation::plc`]); here is how a person sets it up and what they see of it.
//!
//! # Semantics
//! - **Setup** ([`setup`]) says where the program runs, tests that it answers and takes the person's yes to write to it. **Test** only reads.
//! - **Connect** joins the trial, and begins one where none runs. A trial that begins anew while it is joined is joined again.
//! - **Manage ▸ PLC** ([`names`]) says which variable each channel is. Names can be read without a trial, so they are matched before one runs:
//!   the drawing can't be changed while it does.
//! - The page has a mark at each channel ([`marks`]), the line over the page says how the link stands ([`line`]), and **Check** has the inputs that
//!   the program does not get.
//! - **A window that closes** waits until the inputs of the PLC are 0 again, as long as the last round may take, and says so.
//! - The address, the yes to it and the scales are the window's own state on this computer ([`kept`]), never the project's.
//! - The program brings the way to a PLC ([`way`]). Nothing here asks a PLC on the window's thread ([`looking`]).

pub mod kept;
mod line;
mod looking;
pub(super) mod marks;
pub(super) mod names;
mod scale;
mod setup;
pub mod way;
mod words;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ecad_engine::simulation::plc::channels::{Direction, Stands, rows};
use ecad_engine::simulation::plc::{LAST_ROUND, Now, PlcStatus};
use ecad_plc_link::session::{End, Ending};
use ecad_simulation::model::Thing;
use ecad_text_macros::tr;
use eframe::egui;

pub(super) use line::LEAVES;

use kept::Kept;
use marks::Mark;
use way::PlcWay;

use super::manage::Part;
use crate::commands::ribbon::PlcLinkRun;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::shell::{Tab, Workspace};

/// How long a window that closes waits before it says what for.
const UNNOTICED: Duration = Duration::from_millis(150);
/// How long it waits at most: the last round, and the call to the PLC that is under way when its time is up.
const CLOSES_WITHIN: Duration = LAST_ROUND.saturating_add(Duration::from_secs(3));
/// How often it looks whether it can close.
const LOOKS: Duration = Duration::from_millis(30);
/// How long the end of a link is told that went well, in seconds of the window.
const TOLD_S: f64 = 10.0;

/// An input of the PLC that its program does not get.
#[derive(Debug, Clone)]
pub(super) struct Unmatched {
    pub(super) thing: Thing,
    pub(super) says: String,
}

/// The PLC link between frames.
#[derive(Default)]
pub(crate) struct PlcLink {
    way: Option<Arc<dyn PlcWay>>,
    /// What is kept for the project shown, as of this frame.
    kept: Kept,
    setup: Option<setup::Setup>,
    looking: looking::Looking,
    pub(super) names: names::Names,
    scaling: Option<scale::Scaling>,
    /// The person asked for a link and did not end it.
    is_wanted: bool,
    /// How the link stood in the last frame. `None`: there is none.
    pub(super) status: Option<PlcStatus>,
    now: Vec<Now>,
    /// What the page has at each channel, and the inputs that the program does not get, by the names of the last connection.
    marks: BTreeMap<Thing, Mark>,
    pub(super) unmatched: Vec<Unmatched>,
    /// The trial and the names these were read for.
    marked: Option<(u64, Arc<ecad_engine::simulation::plc::channels::PlcNames>)>,
    /// Counts how often they changed.
    pub(super) changes: u64,
    /// The end of the last link, and since when it is told, in seconds of the window.
    ending: Option<Ending>,
    told: Option<f64>,
    /// The person read that the PLC is slow.
    read_slow: bool,
    /// Since when a window that is to close waits.
    closing: Option<Instant>,
}

impl PlcLink {
    /// What stays when a trial is over.
    pub(super) fn without_trial(self) -> PlcLink {
        PlcLink {
            status: None,
            now: Vec::new(),
            marks: BTreeMap::new(),
            unmatched: Vec::new(),
            marked: None,
            read_slow: false,
            changes: self.changes + 1,
            ..self
        }
    }

    /// Closes Setup and the scale: what is typed there is of the project that was shown.
    pub(super) fn close_windows(&mut self) {
        (self.setup, self.scaling) = (None, None);
    }

    /// Whether `thing` is a channel that has its variable in the PLC.
    pub(super) fn is_joined_at(&self, thing: Thing) -> bool {
        matches!(self.marks.get(&thing), Some(Mark::Joined(_)))
    }

    /// The marks that belong on a page with these symbols.
    pub(super) fn on_page(&self, symbols: &[ecad_simulation::page::Symbol], painter: &egui::Painter, scale: f64) -> Vec<marks::Wanted> {
        marks::wanted(&self.marks, symbols, painter, scale)
    }

    pub(super) fn is_joined(&self) -> bool {
        self.status.is_some()
    }

    /// How many times real time the circuit goes with the PLC. `None`: it goes at its own speed.
    pub(super) fn matched_speed(&self) -> Option<f64> {
        let status = self.status.as_ref().filter(|status| status.is_matching_speed)?;
        status.pace.map(|pace| pace.speed)
    }

    /// Whether the last link still puts the inputs of the PLC back to 0.
    fn is_ending(&self) -> bool {
        !self.is_joined() && self.ending.as_ref().is_some_and(|ending| ending.how().is_none())
    }
}

impl App {
    /// Hands the app a way to a PLC. The program does it as it starts, where there is one on this computer.
    pub fn set_plc_way(&mut self, way: Arc<dyn PlcWay>) {
        self.simulation.plc.way = Some(way);
    }

    /// Whether the trial is joined to a PLC.
    pub fn is_plc_joined(&self) -> bool {
        self.simulation.plc.is_joined()
    }

    /// What is kept of the link for this project.
    pub(super) fn plc_kept(&mut self) -> Kept {
        self.simulation_view().plc
    }

    fn keep_plc(&mut self, change: impl FnOnce(&mut Kept)) {
        self.keep_simulation_view(|view| change(&mut view.plc));
        self.simulation.plc.kept = self.plc_kept();
    }

    /// The link's part of a frame in which Simulation is shown, before anything is drawn.
    pub(super) fn plc_goes_on(&mut self, ctx: &egui::Context) {
        self.simulation.plc.kept = self.plc_kept();
        self.take_answers(ctx);
        self.plc_setup(ctx);
        self.scale_dialog(ctx);
        let plc = &mut self.simulation.plc;
        if plc.is_ending() {
            ctx.request_repaint_after(LOOKS);
        } else if !plc.is_joined() && plc.ending.is_some() {
            let now = ctx.input(|i| i.time);
            let since = *plc.told.get_or_insert(now);
            let went_well = matches!(plc.ending.as_ref().and_then(Ending::how), Some(End::PutBack | End::LeftAsItWas));
            if went_well && now - since >= TOLD_S {
                plc.ending = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }
    }

    /// Reads how the link of the trial stands.
    pub(super) fn read_plc(&mut self) {
        let read = self.trial(|_, t| t.plc_status().map(|status| (status, t.plc_names(), t.plc_now()))).flatten();
        let Some((status, list, now)) = read else {
            if self.simulation.plc.is_joined() {
                let plc = std::mem::take(&mut *self.simulation.plc);
                *self.simulation.plc = plc.without_trial();
            }
            return;
        };
        let plc = &mut self.simulation.plc;
        // Told again when it is slow again.
        plc.read_slow &= status.pace.is_some_and(|pace| pace.is_slow);
        (plc.status, plc.now) = (Some(status), now);
        let of = self.plc_kept().address();
        if let (Some(of), Some(list)) = (of, list.filter(|list| !list.is_empty())) {
            self.index_names(of, list);
        }
        self.mark_channels();
    }

    /// Reads what each channel is in the PLC, where its names are others.
    fn mark_channels(&mut self) {
        let Some(names) = self.plc_names() else { return };
        let serial = self.simulation.serial;
        if self.simulation.plc.marked.as_ref().is_some_and(|(of, was)| *of == serial && Arc::ptr_eq(was, &names)) {
            return;
        }
        let read = self.trial(|p, t| {
            let (mut marks, mut unmatched) = (BTreeMap::new(), Vec::new());
            for row in rows(&t.plc_channels(p), Some(&names)) {
                let Some(thing) = t.thing_of(&row.channel.id) else { continue };
                if let (Stands::Matched(_), Some(variable)) = (&row.stands, row.channel.variable) {
                    marks.insert(thing, Mark::Joined(variable));
                } else if row.channel.direction == Direction::ToPlc && !matches!(row.stands, Stands::Safety | Stands::NotTried) {
                    let says = words::not_got(&row.stands, |id| t.thing_of(id).map(|thing| t.name(thing)));
                    marks.insert(thing, Mark::NotMatched(says.clone()));
                    unmatched.push(Unmatched { thing, says });
                }
            }
            (marks, unmatched)
        });
        if let Some((marks, unmatched)) = read {
            let plc = &mut self.simulation.plc;
            (plc.marks, plc.unmatched) = (marks, unmatched);
            plc.marked = Some((serial, names));
            plc.changes += 1;
        }
    }

    /// What the words under the pointer say of the channel `thing`.
    pub(super) fn plc_says_of(&self, thing: Thing) -> Option<String> {
        let plc = &self.simulation.plc;
        Some(match plc.marks.get(&thing)? {
            Mark::Joined(variable) => tr!("simulation.plc.tip", name = variable.clone()),
            Mark::NotMatched(says) => says.clone(),
        })
    }

    /// Joins the trial to the approved PLC, and begins one where there is none. With no approved address it leads to Setup.
    fn connect_plc(&mut self) {
        if self.simulation.plc.way.is_none() || self.plc_kept().approved().is_none() {
            self.open_plc_setup();
            return;
        }
        self.simulation.plc.is_wanted = true;
        if self.simulation.is_on {
            self.join_plc();
        } else {
            // It is joined as it begins.
            self.start_simulation(true);
        }
    }

    /// Joins the trial that has begun, where the person wants a link.
    pub(super) fn join_plc(&mut self) {
        if !self.simulation.plc.is_wanted {
            return;
        }
        let kept = self.plc_kept();
        let (true, Some(way), Some(to)) = (self.simulation.is_on, self.simulation.plc.way.clone(), kept.approved()) else {
            self.simulation.plc.is_wanted = false;
            return;
        };
        let mut join = way.join(to);
        join.scales = kept.scales.into_iter().collect();
        match self.trial_mut(|p| p.join_plc(join).map(|()| p.plc_ending().cloned())) {
            Some(Ok(ending)) => {
                let plc = &mut self.simulation.plc;
                (plc.ending, plc.told, plc.read_slow, plc.marked) = (ending, None, false, None);
                self.read_plc();
            }
            Some(Err(why)) => {
                self.simulation.plc.is_wanted = false;
                self.refuse(tr!("simulation.plc.link"), words::not_joined(&why), None);
            }
            None => self.simulation.plc.is_wanted = false,
        }
    }

    /// Ends the link. The trial goes on.
    fn disconnect_plc(&mut self) {
        self.simulation.plc.is_wanted = false;
        self.trial_mut(|p| p.trial_mut().map(ecad_engine::simulation::Trial::leave_plc));
        self.read_plc();
    }

    /// The person ended the trial, and the link with it.
    pub(super) fn want_no_plc(&mut self) {
        self.simulation.plc.is_wanted = false;
    }

    fn match_plc_speed(&mut self, is_on: bool) {
        self.trial_mut(|p| p.trial_mut().map(|t| t.match_plc_speed(is_on)));
        self.read_plc();
    }

    /// Whether a button of the link can run now, and why not.
    pub(super) fn plc_run_enabled(&self, run: PlcLinkRun) -> Result<(), Greyed> {
        let plc = &self.simulation.plc;
        let no_way = plc.way.is_none().then(|| tr!("simulation.plc.no_way"));
        let why = match run {
            PlcLinkRun::Setup | PlcLinkRun::Disconnect => None,
            PlcLinkRun::Connect => {
                let not_approved = plc.kept.approved().is_none().then(|| tr!("simulation.plc.not_approved"));
                let testing = self.simulation.now.is_testing.then(|| tr!("simulation.script.is_running"));
                no_way.or(not_approved).or(testing).or(plc.is_ending().then(|| tr!("simulation.plc.end.pending")))
            }
            PlcLinkRun::MatchSpeed => (!plc.is_joined()).then(|| tr!("simulation.plc.connect_first")),
            PlcLinkRun::ReadNames => {
                let no_address = plc.kept.address().is_none().then(|| tr!("simulation.plc.no_address"));
                let joined = plc.is_joined().then(|| tr!("simulation.plc.names_are_read"));
                no_way.or(no_address).or(joined).or(plc.looking.is_looking().then(|| tr!("simulation.plc.testing")))
            }
            PlcLinkRun::UseNames => {
                let running = self.simulation.is_on.then(|| tr!("simulation.plc.stop_first"));
                let none = (plc.names.suggested() == 0).then(|| tr!("simulation.plc.no_suggestions"));
                running.or(none)
            }
        };
        why.map_or(Ok(()), |why| Err(Greyed::from(why)))
    }

    /// Whether a button of the link is lit.
    pub(super) fn plc_run_lit(&self, run: PlcLinkRun) -> bool {
        let plc = &self.simulation.plc;
        match run {
            PlcLinkRun::Disconnect => true,
            PlcLinkRun::MatchSpeed => plc.status.as_ref().is_some_and(|status| status.is_matching_speed),
            PlcLinkRun::ReadNames => plc.looking.is_looking(),
            PlcLinkRun::Setup | PlcLinkRun::Connect | PlcLinkRun::UseNames => false,
        }
    }

    /// Runs a button of the link.
    pub(super) fn run_of_plc(&mut self, run: PlcLinkRun) {
        if !self.simulation_shown() {
            self.choose_workspace(Workspace::Simulation);
        }
        match run {
            PlcLinkRun::Setup => self.open_plc_setup(),
            PlcLinkRun::Connect => self.connect_plc(),
            PlcLinkRun::Disconnect => self.disconnect_plc(),
            PlcLinkRun::MatchSpeed => self.match_plc_speed(!self.plc_run_lit(run)),
            PlcLinkRun::ReadNames => self.look_at_plc(),
            PlcLinkRun::UseNames => self.use_suggestions(),
        }
    }

    /// A click on **Connect** while it is grey for want of an approved address leads to Setup. `at`: where the button is.
    pub(super) fn connect_leads_to_setup(&mut self, ui: &egui::Ui, at: egui::Rect) {
        let clicked = ui.input(|i| i.pointer.primary_clicked().then(|| i.pointer.interact_pos()).flatten());
        let is_on_it = clicked.is_some_and(|pos| at.contains(pos) && ui.ctx().layer_id_at(pos) == Some(ui.layer_id()));
        if is_on_it && (self.simulation.plc.way.is_none() || self.simulation.plc.kept.approved().is_none()) {
            self.open_plc_setup();
        }
    }

    /// Goes to the table of the names.
    fn show_plc_names(&mut self) {
        self.choose_workspace(Workspace::Simulation);
        self.shell.state.set_tab(Tab::Manage);
        self.simulation.manage.part = Part::Plc;
        if self.plc_names().is_none() && self.plc_run_enabled(PlcLinkRun::ReadNames).is_ok() {
            self.look_at_plc();
        }
    }

    /// Whether a window that is to close has to wait for the last round to the PLC. The trial ends here.
    pub fn plc_holds_the_close(&mut self) -> bool {
        if self.simulation.is_on && self.simulation.plc.is_joined() {
            self.stop_simulation();
        }
        let plc = &mut self.simulation.plc;
        let Some(ending) = &plc.ending else { return false };
        let since = *plc.closing.get_or_insert_with(Instant::now);
        let is_over = ending.wait(if since.elapsed() < UNNOTICED { UNNOTICED } else { Duration::ZERO }).is_some();
        if is_over {
            plc.closing = None;
        }
        !is_over
    }

    /// Goes on with a window that waits to close, once the last round is over or its time is up.
    pub(crate) fn plc_goes_on_closing(&mut self, ctx: &egui::Context) {
        let plc = &mut self.simulation.plc;
        let Some(since) = plc.closing else { return };
        ctx.request_repaint_after(LOOKS);
        let is_late = since.elapsed() >= CLOSES_WITHIN;
        if is_late {
            // Nothing more is waited for.
            plc.ending = None;
        }
        if is_late || !plc.is_ending() {
            plc.closing = None;
            self.cad.quit_requested = true;
        }
    }

    /// Says what a window that is to close waits for.
    pub(crate) fn plc_closing_dialog(&self, ctx: &egui::Context) {
        if self.simulation.plc.closing.is_some() {
            line::closing(ctx);
        }
    }

    /// Waits for the last round as the program ends, for a window that closed without asking.
    pub(crate) fn wait_for_plc(&self) {
        if let Some(ending) = &self.simulation.plc.ending {
            ending.wait(CLOSES_WITHIN);
        }
    }
}
