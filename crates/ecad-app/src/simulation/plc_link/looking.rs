//! What is asked beside the window: what is known of this computer, and the names of a PLC made ready to look up.
//!
//! # Semantics
//! - The window never waits for an answer: it is taken in a later frame.
//! - The names are those of one address, and are known as long as the PLC is connected. After that they can still be picked from, while that is the
//!   address that is set.

use std::sync::Arc;
use std::time::Duration;

use ecad_engine::background::{At, Jobs};
use ecad_engine::simulation::plc::channels::PlcNames;
use ecad_plc_link::address::Address;
use ecad_plc_link::plc::Variable;

use super::way::ThisComputer;
use crate::shell::app::App;

/// How often the window looks for an answer.
const AGAIN: Duration = Duration::from_millis(50);

enum Came {
    Here(ThisComputer),
    Indexed(Arc<PlcNames>),
}

/// What is asked, and what came.
#[derive(Default)]
pub(super) struct Looking {
    jobs: Jobs<Came>,
    asked_here: bool,
    pub(super) here: Option<ThisComputer>,
    pub(super) names: Option<Arc<PlcNames>>,
    /// Those read last, with the address they are of.
    last: Option<(Address, Arc<PlcNames>)>,
    /// The list that is made ready, or was last.
    indexed: Option<Arc<[Variable]>>,
}

impl Looking {
    /// Forgets the names: no PLC is connected.
    pub(super) fn forget_names(&mut self) {
        (self.names, self.indexed) = (None, None);
    }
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

    /// Asks what is known of this computer, once.
    pub(super) fn ask_this_computer(&mut self) {
        let Some(way) = self.simulation.plc.way.clone().filter(|_| !self.simulation.plc.looking.asked_here) else { return };
        self.simulation.plc.looking.asked_here = self.ask_beside(move || Came::Here(way.here()));
    }

    /// Makes the names ready that the PLC lists.
    pub(super) fn index_names(&mut self, list: Arc<[Variable]>) {
        let looking = &self.simulation.plc.looking;
        let is_same = |was: &Arc<[Variable]>| Arc::ptr_eq(was, &list) || was[..] == list[..];
        if looking.indexed.as_ref().is_some_and(is_same) {
            return;
        }
        let made = list.clone();
        if self.ask_beside(move || Came::Indexed(Arc::new(PlcNames::of(list)))) {
            self.simulation.plc.looking.indexed = Some(made);
        }
    }

    /// Takes what came since the last frame.
    pub(super) fn take_answers(&mut self, ctx: &eframe::egui::Context) {
        let at = self.simulation.plc.kept.address();
        let looking = &mut self.simulation.plc.looking;
        for (_, came) in looking.jobs.take_any() {
            match came {
                Ok(Came::Here(here)) => looking.here = Some(here),
                // One that was made for a list that is not wanted any more is dropped.
                Ok(Came::Indexed(names)) if looking.indexed.as_ref().is_some_and(|of| Arc::ptr_eq(of, names.list())) => {
                    looking.last = at.map(|at| (at, names.clone()));
                    looking.names = Some(names);
                }
                Ok(Came::Indexed(_)) | Err(_) => {}
            }
        }
        if looking.jobs.running() > 0 {
            ctx.request_repaint_after(AGAIN);
        }
    }

    /// The names that can be picked from: those read last of the PLC that is set, connected or not.
    pub(super) fn plc_names_to_pick(&self) -> Option<Arc<PlcNames>> {
        let plc = &self.simulation.plc;
        let last = plc.looking.last.as_ref().filter(|(at, _)| Some(*at) == plc.kept.address());
        plc.looking.names.clone().or_else(|| last.map(|(_, names)| names.clone()))
    }

    /// The names of the PLC that is connected. `None`: they were not read yet.
    pub(super) fn plc_names(&self) -> Option<Arc<PlcNames>> {
        self.simulation.plc.looking.names.clone()
    }
}
