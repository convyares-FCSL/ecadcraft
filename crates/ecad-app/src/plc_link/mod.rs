//! The **PLC link**: a person's own PLC program, connected by the names of its variables for the PLC workspace and for Simulation, and there joined to
//! the trial. The joining is the engine's ([`ecad_engine::simulation::plc`]); here is how a person sets it up and what they see of it.
//!
//! # Semantics
//! - **There are two things, and a button for each.** **Connect** ([`connect`]) is whether the PLC is there: that its program runs, and the names of its variables. It
//!   neither reads nor writes a value, needs nobody's yes, and stays until **Disconnect**, whether a trial runs or not. **PLC live** is that the
//!   values go both ways: it joins the trial, and begins one where none runs.
//! - **There is one connection, for both workspaces.** **Setup**, **Connect** and **Disconnect** are in the ribbon of both, and going from one to the
//!   other changes nothing of it. In the PLC workspace its lists offer the names and mark those the PLC does not have ([`listed`]). Values, live and
//!   the switches of the channels are Simulation's alone.
//! - **Connect matches the names** ([`matching`]): a channel with no variable, or with one that the PLC does not have, gets the one that is suggested. That
//!   is stored in one step to undo, before a trial begins.
//! - **What stays:** with live off, or the trial over, every value stays as it was last. **Disconnect** puts the PLC's inputs back to 0 and the outputs in
//!   the drawing off, and so does closing the project or the window. A channel that is switched off is at 0 by itself.
//! - **Setup** ([`setup`]) says where the program runs, connects to it, and takes the person's yes to write to it, without which nothing goes live.
//! - A trial that begins anew while it is live goes on live.
//! - **Manage ▸ PLC** says which variable each channel is. That is the one thing of the drawing that can be changed while a trial runs, and not while
//!   it is live. A channel is switched on and off at any time, there and from its right-click.
//! - No button here does what one of the ribbon does, which stands above both tabs: the line and the page only say what to press.
//! - The page has a mark at each channel ([`marks`]), the line over the page says how the link stands ([`line`]), and **Check** has the inputs that
//!   the program does not get.
//! - **A window that closes** waits until the inputs of the PLC are 0 again, as long as the last round may take, and says so.
//! - The address, the yes to it, the scales and which channels are off are the window's own state on this computer ([`kept`]), never the project's.
//! - **A PLC of another maker** is reached through its OPC UA server ([`opc_ua`]), where the program was built with that. Without it nothing here offers it, and a
//!   kept address of one is said to be out of reach. Its password is in memory alone, for the project it was typed in.
//! - The program brings the ways to a PLC ([`way`]). Nothing here asks a PLC on the window's thread.

mod connect;
pub mod kept;
mod line;
pub mod listed;
mod looking;
pub(super) mod marks;
mod matching;
pub(super) mod names;
pub(crate) mod offers;
mod opc_ua;
mod scale;
mod setup;
pub mod way;
mod words;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ecad_engine::simulation::plc::channels::{Stands, rows};
use ecad_engine::simulation::plc::{LAST_ROUND, Now, PlcStatus};
use ecad_engine::simulation::things::Kept as Id;
use ecad_plc_link::access::{Access, Password};
use ecad_plc_link::address::{Address, Approved};
use ecad_plc_link::session::{End, Ending, Standing};
use ecad_plc_link::watch::Seen;
use ecad_simulation::model::Thing;
use ecad_text_macros::tr;
use eframe::egui;

pub(super) use line::LEAVES;

use kept::{Kept, Protocol};
use marks::Mark;
use way::{OpcUaWay, PlcWay};

use crate::commands::ribbon::PlcLinkRun;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::shell::{Tab, Workspace};
use crate::simulation::manage::Part;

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

/// A channel that a PLC can work or read, for its right-click.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Controlled {
    id: Id,
    pub(super) is_on: bool,
    /// It has no variable that the PLC knows, and can be given one now.
    pub(super) can_match: bool,
}

/// How the channels of the drawing stand with the names of the PLC.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Tally {
    /// Those that have their variable.
    pub(super) matched: usize,
    /// Those that can have one and are not switched off.
    pub(super) of: usize,
}

/// The way to the PLC that is set, with what it takes.
enum Reach {
    Ads(Arc<dyn PlcWay>),
    OpcUa(Arc<dyn OpcUaWay>, Access),
}

impl Reach {
    fn watch(&self, at: Address) -> Result<ecad_plc_link::watch::Watch, ecad_plc_link::session::NoThread> {
        match self {
            Reach::Ads(way) => way.watch(at),
            Reach::OpcUa(way, access) => way.watch(at, access.clone()),
        }
    }

    fn join(&self, to: Approved) -> ecad_engine::simulation::plc::Join {
        match self {
            Reach::Ads(way) => way.join(to),
            Reach::OpcUa(way, access) => way.join(to, access.clone()),
        }
    }
}

/// The PLC link between frames.
#[derive(Default)]
pub(crate) struct PlcLink {
    way: Option<Arc<dyn PlcWay>>,
    /// `None`: the program was built without it.
    opc_ua: Option<Arc<dyn OpcUaWay>>,
    /// The password for an OPC UA server, with the project it was typed in.
    password: Option<(String, Password)>,
    /// What is kept for the project shown, as of this frame.
    kept: Kept,
    setup: Option<setup::Setup>,
    looking: looking::Looking,
    pub(super) names: names::Names,
    scaling: Option<scale::Scaling>,
    /// The PLC that is connected.
    connection: Option<connect::Connection>,
    /// How that stood in this frame.
    pub(super) seen: Option<Seen>,
    /// The person asked for live and did not end it.
    wants_live: bool,
    /// How the trial is joined, as of the last frame. `None`: it is not live.
    pub(super) status: Option<PlcStatus>,
    /// What the channels that are joined and should not be missing are called.
    not_joined: Vec<String>,
    /// What each channel had in the PLC, as of the last frame that was live.
    now: Vec<Now>,
    /// Something was written since it was connected, so that values of the drawing are in the PLC still.
    is_held: bool,
    tally: Tally,
    /// What the channels are called that can have a variable and have none that the PLC knows.
    missing: Vec<String>,
    /// What the page has at each channel, and the inputs that the program does not get, by the names of the last connection.
    marks: BTreeMap<Thing, Mark>,
    pub(super) unmatched: Vec<Unmatched>,
    /// What the channels were read of.
    followed: Option<names::Followed>,
    /// What **Connect** matched, until a person has read it.
    notice: Option<matching::Notice>,
    /// The lists of the PLC workspace beside the names. `None`: another workspace is shown, or the names are not known.
    pub(crate) listed: Option<Arc<listed::Listed>>,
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
    /// Why this program can't reach a PLC in the way that is set. `None`: it can.
    fn no_way(&self) -> Option<&'static str> {
        match self.kept.protocol {
            Protocol::OpcUa if self.opc_ua.is_none() => Some(tr!("simulation.plc.no_opcua")),
            Protocol::Ads if self.way.is_none() && self.opc_ua.is_some() => Some(tr!("simulation.plc.no_ads")),
            Protocol::Ads if self.way.is_none() => Some(tr!("simulation.plc.no_way")),
            Protocol::Ads | Protocol::OpcUa => None,
        }
    }

    /// The way to the PLC that is set, or why it can't be gone.
    fn reach(&self) -> Result<Reach, &'static str> {
        match (self.kept.protocol, &self.way, &self.opc_ua) {
            (Protocol::Ads, Some(way), _) => Ok(Reach::Ads(way.clone())),
            (Protocol::OpcUa, _, Some(way)) => {
                let password = self.password.as_ref().map(|(_, password)| password.clone()).unwrap_or_default();
                self.kept.access(password).map(|access| Reach::OpcUa(way.clone(), access)).map_err(words::lacks)
            }
            (Protocol::Ads, None, _) | (Protocol::OpcUa, _, None) => Err(self.no_way().unwrap_or_default()),
        }
    }

    /// What stays when a trial is over.
    pub(super) fn without_trial(self) -> PlcLink {
        PlcLink {
            status: None,
            not_joined: Vec::new(),
            marks: BTreeMap::new(),
            unmatched: Vec::new(),
            followed: None,
            read_slow: false,
            changes: self.changes + 1,
            ..self
        }
    }

    /// Closes Setup and the scale: what is typed there is of the project that was shown.
    pub(super) fn close_windows(&mut self) {
        (self.setup, self.scaling) = (None, None);
    }

    /// The marks that belong on a page with these symbols.
    pub(super) fn on_page(&self, symbols: &[ecad_simulation::page::Symbol], painter: &egui::Painter, scale: f64) -> Vec<marks::Wanted> {
        marks::wanted(&self.marks, symbols, painter, scale)
    }

    /// Whether a PLC is connected, or is tried again and again.
    fn is_connected(&self) -> bool {
        self.connection.as_ref().is_some_and(|connection| !connection.is_over)
    }

    /// Whether the PLC is connected and its program runs.
    pub(super) fn is_there(&self) -> bool {
        self.seen.as_ref().is_some_and(|seen| seen.standing == Standing::Working)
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
        !self.is_held && self.ending.as_ref().is_some_and(|ending| ending.how().is_none())
    }
}

impl App {
    /// Hands the app a way to a PLC. The program does it as it starts, where there is one on this computer.
    pub fn set_plc_way(&mut self, way: Arc<dyn PlcWay>) {
        self.plc_link.way = Some(way);
    }

    /// Hands the app the way to OPC UA servers. A program that was built with it does it as it starts.
    pub fn set_opc_ua_way(&mut self, way: Arc<dyn OpcUaWay>) {
        self.plc_link.opc_ua = Some(way);
    }

    /// Whether this program was built with OPC UA. All that says a word of it asks this.
    pub fn has_opc_ua(&self) -> bool {
        self.plc_link.opc_ua.is_some()
    }

    /// Whether a PLC is connected, live or not.
    pub fn is_plc_connected(&self) -> bool {
        self.plc_link.is_connected()
    }

    /// Whether the trial is joined to a PLC, so that values go both ways.
    pub fn is_plc_live(&self) -> bool {
        self.plc_link.is_joined()
    }

    /// What is kept of the link for this project.
    pub(super) fn plc_kept(&mut self) -> Kept {
        self.simulation_view().plc
    }

    fn keep_plc(&mut self, change: impl FnOnce(&mut Kept)) {
        self.keep_simulation_view(|view| change(&mut view.plc));
        self.plc_link.kept = self.plc_kept();
    }

    /// The link's part of a frame in which Simulation is not shown, before anything is drawn. In the PLC workspace it goes on, but for the values, which
    /// are of a trial.
    pub(crate) fn plc_goes_on_beside(&mut self, ctx: &egui::Context) {
        if self.shell.state.workspace != Workspace::Plc || !self.project_open() {
            if !self.simulation_shown() {
                self.plc_link.close_windows();
            }
            self.plc_link.listed = None;
            return;
        }
        self.plc_link.scaling = None;
        self.plc_link.kept = self.plc_kept();
        self.connection_goes_on(ctx);
        self.take_answers(ctx);
        self.match_names();
        self.hold_lists_against_names();
        self.plc_setup(ctx);
        self.tell_the_end(ctx);
    }

    /// Has the lists of the PLC workspace beside the names of the PLC, made again where either changed.
    fn hold_lists_against_names(&mut self) {
        let (Some(names), Some(project)) = (self.plc_names(), self.project.clone()) else {
            self.plc_link.listed = None;
            return;
        };
        let key = self.project_key();
        let was = self.plc_link.listed.take();
        let read = project.read(&mut self.cad.session, |p, _| {
            let of = (key, p.change_count());
            let same = was.clone().filter(|was| was.is_of(&names, &of));
            same.unwrap_or_else(|| Arc::new(listed::Listed::new(names, of, p.ledger.document())))
        });
        // A project that is busy keeps those it had.
        self.plc_link.listed = read.ok().or(was);
    }

    /// The link's part of a frame in which Simulation is shown, before anything is drawn.
    pub(super) fn plc_goes_on(&mut self, ctx: &egui::Context) {
        self.plc_link.kept = self.plc_kept();
        self.connection_goes_on(ctx);
        self.take_answers(ctx);
        self.match_names();
        self.follow_names();
        self.go_on_live();
        self.plc_setup(ctx);
        self.scale_dialog(ctx);
        self.tell_the_end(ctx);
    }

    /// Follows the end of the last link, which is told for a while.
    fn tell_the_end(&mut self, ctx: &egui::Context) {
        let plc = &mut self.plc_link;
        if plc.is_ending() {
            ctx.request_repaint_after(LOOKS);
        } else if !plc.is_held && plc.ending.is_some() {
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
        let read = self.trial(|_, t| {
            t.plc_status().map(|status| {
                let name = |id: &ecad_engine::simulation::things::Kept| t.thing_of(id).map(|thing| t.name(thing));
                let not_joined: Vec<String> = status.not_joined.iter().filter_map(name).collect();
                (status, not_joined, t.plc_names(), t.plc_now())
            })
        });
        let Some((status, not_joined, list, now)) = read.flatten() else {
            if self.plc_link.is_joined() {
                let plc = std::mem::take(&mut *self.plc_link);
                *self.plc_link = plc.without_trial();
            }
            return;
        };
        let plc = &mut self.plc_link;
        // Told again when it is slow again.
        plc.read_slow &= status.pace.is_some_and(|pace| pace.is_slow);
        (plc.status, plc.not_joined, plc.now) = (Some(status), not_joined, now);
        if let Some(list) = list.filter(|list| !list.is_empty()) {
            self.index_names(list);
        }
        self.follow_names();
    }

    /// What the words under the pointer say of the channel `thing`.
    pub(super) fn plc_says_of(&self, thing: Thing) -> Option<String> {
        let plc = &self.plc_link;
        Some(match plc.marks.get(&thing)? {
            Mark::Joined(variable) => tr!("simulation.plc.tip", name = variable.clone()),
            Mark::NotMatched(says) => says.clone(),
        })
    }

    /// Has the values go both ways: joins the trial, and begins one where there is none. Without the person's yes to write it leads to Setup, and goes on
    /// from there.
    fn go_live(&mut self) {
        if !self.plc_link.is_there() || self.plc_link.is_joined() {
            return;
        }
        if self.plc_kept().approved().is_none() {
            self.open_plc_setup(true);
        } else {
            self.plc_link.wants_live = true;
            self.go_on_live();
        }
    }

    /// Goes live once the names are matched, where a person asked for it.
    fn go_on_live(&mut self) {
        let plc = &self.plc_link;
        if !plc.wants_live || plc.is_joined() || plc.is_matching() {
            return;
        }
        if self.is_simulating() {
            self.join_plc();
        } else {
            // It is joined as it begins.
            self.start_simulation(true);
        }
        self.plc_link.wants_live = self.plc_link.is_joined();
    }

    /// Joins the trial that has begun, where the person wants it live.
    pub(super) fn join_plc(&mut self) {
        if !self.plc_link.wants_live {
            return;
        }
        let kept = self.plc_kept();
        let (true, Ok(way), Some(to)) = (self.is_simulating(), self.plc_link.reach(), kept.approved()) else {
            self.plc_link.wants_live = false;
            return;
        };
        let mut join = way.join(to);
        join.own = kept.own();
        match self.trial_mut(|p| p.join_plc(join).map(|()| p.plc_ending().cloned())) {
            Some(Ok(ending)) => {
                let plc = &mut self.plc_link;
                (plc.ending, plc.told, plc.read_slow, plc.is_held) = (ending, None, false, true);
                self.read_plc();
            }
            Some(Err(why)) => {
                self.plc_link.wants_live = false;
                self.refuse(tr!("simulation.plc.link"), words::not_joined(&why), None);
            }
            None => self.plc_link.wants_live = false,
        }
    }

    /// Has nothing go over any more. Every value stays, the PLC stays connected, and the trial goes on.
    fn end_live(&mut self) {
        self.plc_link.wants_live = false;
        self.trial_mut(|p| p.trial_mut().map(ecad_engine::simulation::Trial::leave_plc));
        self.read_plc();
    }

    /// Has the trial that begins next be live.
    pub(super) fn want_plc(&mut self) {
        self.plc_link.wants_live = true;
    }

    /// The person ended the trial, and live with it.
    pub(super) fn want_no_plc(&mut self) {
        self.plc_link.wants_live = false;
    }

    fn match_plc_speed(&mut self, is_on: bool) {
        self.trial_mut(|p| p.trial_mut().map(|t| t.match_plc_speed(is_on)));
        self.read_plc();
    }

    /// Whether a button of the link can run now, and why not.
    pub(super) fn plc_run_enabled(&self, run: PlcLinkRun) -> Result<(), Greyed> {
        let plc = &self.plc_link;
        let no_way = plc.no_way();
        let ending = plc.is_ending().then(|| tr!("simulation.plc.end.pending"));
        let why = match run {
            PlcLinkRun::Setup | PlcLinkRun::Disconnect => None,
            PlcLinkRun::Connect => {
                let no_address = plc.kept.address().is_none().then(|| tr!("simulation.plc.no_address"));
                no_way.or(no_address).or(plc.reach().err()).or(ending)
            }
            PlcLinkRun::Live if plc.is_joined() => None,
            PlcLinkRun::Live => {
                let not_there = (!plc.is_there()).then(|| tr!("simulation.plc.connect_first"));
                let testing = self.is_trial_testing().then(|| tr!("simulation.script.is_running"));
                no_way.or(not_there).or(testing)
            }
            PlcLinkRun::MatchSpeed if plc.kept.protocol == Protocol::OpcUa && self.has_opc_ua() => Some(tr!("simulation.plc.opcua.no_speed")),
            PlcLinkRun::MatchSpeed => (!plc.is_joined()).then(|| tr!("simulation.plc.live_first")),
        };
        why.map_or(Ok(()), |why| Err(Greyed::from(why)))
    }

    /// Whether a button of the link is lit.
    pub(super) fn plc_run_lit(&self, run: PlcLinkRun) -> bool {
        let plc = &self.plc_link;
        match run {
            PlcLinkRun::MatchSpeed => plc.status.as_ref().is_some_and(|status| status.is_matching_speed),
            PlcLinkRun::Live => plc.is_joined(),
            // Only what is live is lit.
            PlcLinkRun::Setup | PlcLinkRun::Connect | PlcLinkRun::Disconnect => false,
        }
    }

    /// Runs a button of the link.
    pub(super) fn run_of_plc(&mut self, run: PlcLinkRun) {
        let is_of_values = match run {
            PlcLinkRun::Setup | PlcLinkRun::Connect | PlcLinkRun::Disconnect => false,
            PlcLinkRun::Live | PlcLinkRun::MatchSpeed => true,
        };
        if self.shell.state.workspace == Workspace::Plc && !is_of_values {
            // The lists that the names go into, where how it stands is said.
            if self.shell.state.tab() == Tab::Network {
                self.shell.state.set_tab(Tab::Cards);
            }
        } else if !self.simulation_shown() {
            self.choose_workspace(Workspace::Simulation);
        }
        match run {
            PlcLinkRun::Setup => self.open_plc_setup(false),
            PlcLinkRun::Connect => self.connect_plc(),
            PlcLinkRun::Disconnect => self.disconnect_plc(),
            PlcLinkRun::MatchSpeed => self.match_plc_speed(!self.plc_run_lit(run)),
            PlcLinkRun::Live if self.plc_link.is_joined() => self.end_live(),
            PlcLinkRun::Live => self.go_live(),
        }
    }

    /// A click on **Connect** while it is grey for want of an address leads to Setup. `at`: where the button is.
    pub(super) fn connect_leads_to_setup(&mut self, ui: &egui::Ui, at: egui::Rect) {
        let clicked = ui.input(|i| i.pointer.primary_clicked().then(|| i.pointer.interact_pos()).flatten());
        let is_on_it = clicked.is_some_and(|pos| at.contains(pos) && ui.ctx().layer_id_at(pos) == Some(ui.layer_id()));
        if is_on_it && (self.plc_link.reach().is_err() || self.plc_link.kept.address().is_none()) {
            self.open_plc_setup(false);
        }
    }

    /// Goes to the table of the names.
    fn show_plc_names(&mut self) {
        self.choose_workspace(Workspace::Simulation);
        self.shell.state.set_tab(Tab::Manage);
        self.simulation.manage.part = Part::Plc;
    }

    /// Goes there and opens the list of a channel: of `channel`, else of the first that is not joined.
    fn match_names_by_hand(&mut self, channel: Option<&Id>) {
        self.show_plc_names();
        self.plc_link.names.open_list(channel);
    }

    /// Whether a PLC is set up, so that its channels can be switched.
    pub(super) fn has_plc_set_up(&self) -> bool {
        self.plc_link.kept.address().is_some()
    }

    /// How the channel `thing` stands with the PLC. `None`: no PLC is set up, or it is nothing that can be joined.
    pub(super) fn plc_control_of(&mut self, thing: Thing) -> Option<Controlled> {
        let (Thing::Input(..) | Thing::Output(..), true) = (thing, self.has_plc_set_up()) else { return None };
        let (names, off, is_live) = (self.plc_names(), self.plc_link.kept.own().off, self.plc_link.is_joined());
        self.circuit(|p, t| {
            let id = t.kept(thing)?;
            let row = rows(&t.plc_channels(p), names.as_deref(), &off).into_iter().find(|row| row.channel.id == id)?;
            let is_on = match row.stands {
                Stands::Safety | Stands::NotTried => return None,
                Stands::Off => false,
                Stands::NoName
                | Stands::SameName(_)
                | Stands::NotChecked
                | Stands::Missing
                | Stands::DoesNotFit { .. }
                | Stands::Constant
                | Stands::ReadOnly
                | Stands::Matched(_) => true,
            };
            let can_match = !is_live && is_on && !matches!(row.stands, Stands::Matched(_) | Stands::NotChecked);
            Some(Controlled { id, is_on, can_match })
        })?
    }

    /// Switches **PLC control** of a channel, from its right-click.
    pub(super) fn control_by_plc(&mut self, of: &Controlled, is_on: bool) {
        self.switch_channels(std::slice::from_ref(&of.id), is_on);
    }

    /// **Match…** in the right-click of a channel.
    pub(super) fn match_controlled(&mut self, of: &Controlled) {
        self.match_names_by_hand(Some(&of.id));
    }

    /// Whether a window that is to close has to wait for the last round to the PLC. It is disconnected here.
    pub fn plc_holds_the_close(&mut self) -> bool {
        if self.plc_link.is_held {
            self.disconnect_plc();
        }
        let plc = &mut self.plc_link;
        let Some(ending) = &plc.ending else { return false };
        let since = *plc.closing.get_or_insert_with(Instant::now);
        let is_over = ending.wait(if since.elapsed() < UNNOTICED { UNNOTICED } else { Duration::ZERO }).is_some();
        if is_over {
            plc.closing = None;
        }
        !is_over
    }

    /// In every frame, also with no project: lets go of the PLC of a project that is closed, and goes on with a window that waits to close, once the last
    /// round is over or its time is up.
    pub(crate) fn plc_goes_on_closing(&mut self, ctx: &egui::Context) {
        self.keep_plc_to_its_project();
        self.keep_password_to_its_project();
        let plc = &mut self.plc_link;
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
        if self.plc_link.closing.is_some() {
            line::closing(ctx);
        }
    }

    /// Waits for the last round as the program ends, for a window that closed without asking.
    pub(crate) fn wait_for_plc(&mut self) {
        if self.plc_link.is_held {
            self.disconnect_plc();
        }
        if let Some(ending) = &self.plc_link.ending {
            ending.wait(CLOSES_WITHIN);
        }
    }
}
