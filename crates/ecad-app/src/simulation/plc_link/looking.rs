//! What is asked beside the window: how a PLC answers, what is known of this computer, and the names of a PLC made ready to look up.
//!
//! # Semantics
//! - The window never waits for an answer: it is taken in a later frame.
//! - A PLC is only looked at here ([`ecad_plc_link::plc::PlcDriver::look`]), so nothing is written and nobody has to have approved it.
//! - Names that were read stay until others are, so that they can be matched while nothing runs. They are those of one address.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ecad_engine::background::{At, Jobs};
use ecad_engine::simulation::plc::channels::PlcNames;
use ecad_plc_link::address::Address;
use ecad_plc_link::plc::{Channel, PlcReader, PlcState, Trouble, Variable, VariableKind};

use super::way::{PlcWay, ThisComputer};
use crate::shell::app::App;

/// How often the window looks for an answer.
const AGAIN: Duration = Duration::from_millis(50);
/// The most names whose values are read to see how long an answer takes.
const READ: usize = 100;

/// What came of looking at a PLC.
pub(super) struct Looked {
    pub(super) at: Address,
    pub(super) found: Result<Found, Trouble>,
}

/// A PLC that answered.
#[derive(Clone)]
pub(super) struct Found {
    pub(super) state: PlcState,
    /// `None`: it has no program that lists them.
    pub(super) names: Option<Arc<PlcNames>>,
    /// How long it took to read some values.
    pub(super) took: Option<Duration>,
}

/// The names of the PLC at an address.
#[derive(Clone)]
pub(super) struct Known {
    pub(super) of: Address,
    pub(super) names: Arc<PlcNames>,
}

enum Came {
    Looked(Looked),
    Here(ThisComputer),
    Indexed(Known),
}

/// What is asked, and what came.
#[derive(Default)]
pub(super) struct Looking {
    jobs: Jobs<Came>,
    is_looking: bool,
    asked_here: bool,
    pub(super) looked: Option<Looked>,
    pub(super) here: Option<ThisComputer>,
    pub(super) known: Option<Known>,
    /// The list that is made ready, or was last.
    indexed: Option<Arc<[Variable]>>,
}

impl Looking {
    /// Whether a PLC is asked now.
    pub(super) fn is_looking(&self) -> bool {
        self.is_looking
    }
}

/// Looks at the PLC at `at`.
fn look(way: &dyn PlcWay, at: Address) -> Result<Found, Trouble> {
    let mut plc = way.driver().look(at)?;
    let state = plc.state()?;
    let names = match state {
        PlcState::Running => Some(plc.names()?),
        // A stopped program may still list them.
        PlcState::Stopped | PlcState::Other(_) => plc.names().ok(),
        PlcState::Config | PlcState::NoProgram => None,
    };
    let took = names.as_ref().filter(|_| state == PlcState::Running).map(|names| round(plc.as_mut(), names)).transpose()?;
    Ok(Found { state, names: names.map(|names| Arc::new(PlcNames::of(names.into()))), took })
}

/// How long the values of the first names take.
fn round(plc: &mut dyn PlcReader, names: &[Variable]) -> Result<Duration, Trouble> {
    let usable = names.iter().filter_map(|variable| match variable.kind {
        VariableKind::Usable(kind) => Some(Channel::new(variable.name.clone(), kind)),
        VariableKind::NotUsable(_) => None,
    });
    let some: Vec<Channel> = usable.take(READ).collect();
    // The first time the names are looked up too.
    plc.read(&some)?;
    let began = Instant::now();
    plc.read(&some)?;
    Ok(began.elapsed())
}

impl App {
    /// Whether it is asked now: not while the project is busy.
    fn ask_beside(&mut self, job: impl FnOnce() -> Came + Send + 'static) -> bool {
        let Some(at) = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.at()).ok()) else { return false };
        // What was asked is of the link, whatever state the project is in by then.
        let at = At { head: 0, ..at };
        self.simulation.plc.looking.jobs.spawn(at, job);
        if self.builds_inline {
            self.simulation.plc.looking.jobs.wait(Duration::from_secs(20));
        }
        true
    }

    /// Asks the PLC at the address that is set how it is, and for its names. It only reads.
    pub(super) fn look_at_plc(&mut self) {
        let plc = &mut self.simulation.plc;
        let (Some(way), false) = (plc.way.clone(), plc.looking.is_looking) else { return };
        let Some(at) = self.plc_kept().address() else { return };
        if self.ask_beside(move || Came::Looked(Looked { at, found: look(way.as_ref(), at) })) {
            let looking = &mut self.simulation.plc.looking;
            (looking.is_looking, looking.looked) = (true, None);
        }
    }

    /// Asks what is known of this computer, once.
    pub(super) fn ask_this_computer(&mut self) {
        let Some(way) = self.simulation.plc.way.clone().filter(|_| !self.simulation.plc.looking.asked_here) else { return };
        self.simulation.plc.looking.asked_here = self.ask_beside(move || Came::Here(way.here()));
    }

    /// Makes the names ready that the PLC listed as the trial was joined.
    pub(super) fn index_names(&mut self, of: Address, list: Arc<[Variable]>) {
        let looking = &self.simulation.plc.looking;
        if looking.indexed.as_ref().is_some_and(|was| Arc::ptr_eq(was, &list)) {
            return;
        }
        let is_known = looking.known.as_ref().is_some_and(|known| known.of == of && known.names.list()[..] == list[..]);
        let made = list.clone();
        if is_known || self.ask_beside(move || Came::Indexed(Known { of, names: Arc::new(PlcNames::of(list)) })) {
            self.simulation.plc.looking.indexed = Some(made);
        }
    }

    /// Takes what came since the last frame.
    pub(super) fn take_answers(&mut self, ctx: &eframe::egui::Context) {
        let looking = &mut self.simulation.plc.looking;
        for (_, came) in looking.jobs.take_any() {
            match came {
                Ok(Came::Looked(looked)) => {
                    looking.is_looking = false;
                    if let Ok(Found { names: Some(names), .. }) = &looked.found {
                        looking.known = Some(Known { of: looked.at, names: names.clone() });
                    }
                    looking.looked = Some(looked);
                }
                Ok(Came::Here(here)) => looking.here = Some(here),
                Ok(Came::Indexed(known)) => looking.known = Some(known),
                Err(_) => looking.is_looking = false,
            }
        }
        if looking.jobs.running() > 0 {
            ctx.request_repaint_after(AGAIN);
        }
    }

    /// The names of the PLC at the address that is set. `None`: they were not read yet.
    pub(super) fn plc_names(&mut self) -> Option<Arc<PlcNames>> {
        let at = self.plc_kept().address()?;
        self.simulation.plc.looking.known.as_ref().filter(|known| known.of == at).map(|known| known.names.clone())
    }
}
