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
use ecad_plc_link::access::NotKept;
use ecad_plc_link::address::Address;
use ecad_plc_link::plc::Variable;

use super::way::{OwnCertificate, ThisComputer};
use crate::shell::app::App;

/// How often the window looks for an answer.
const AGAIN: Duration = Duration::from_millis(50);

enum Came {
    Here(ThisComputer),
    Server(Option<String>),
    Indexed(Arc<PlcNames>),
    Own(Result<OwnCertificate, NotKept>),
}

/// What is asked, and what came.
#[derive(Default)]
pub(super) struct Looking {
    jobs: Jobs<Came>,
    asked_here: bool,
    pub(super) here: Option<ThisComputer>,
    asked_server: bool,
    /// The address of the OPC UA server that answers on this computer.
    pub(super) server: Option<String>,
    asked_own: bool,
    /// ECADCraft's own certificate, or why there is none.
    pub(super) own: Option<Result<OwnCertificate, NotKept>>,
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
        self.plc_link.looking.jobs.spawn(at, job);
        if self.builds_inline {
            self.plc_link.looking.jobs.wait(Duration::from_secs(20));
        }
        true
    }

    /// Asks what is known of this computer, once.
    pub(super) fn ask_this_computer(&mut self) {
        let Some(way) = self.plc_link.way.clone().filter(|_| !self.plc_link.looking.asked_here) else { return };
        self.plc_link.looking.asked_here = self.ask_beside(move || Came::Here(way.here()));
    }

    /// Asks whether an OPC UA server answers on this computer, once each time Setup shows OPC UA with no address.
    pub(super) fn ask_server_here(&mut self, is_wanted: bool) {
        if !is_wanted {
            self.plc_link.looking.asked_server = false;
            return;
        }
        let Some(way) = self.plc_link.opc_ua.clone().filter(|_| !self.plc_link.looking.asked_server) else { return };
        self.plc_link.looking.asked_server = self.ask_beside(move || Came::Server(way.here()));
    }

    /// Asks for ECADCraft's own certificate, once, or again where there was none.
    pub(super) fn ask_own_certificate(&mut self) {
        let looking = &self.plc_link.looking;
        let is_known = looking.asked_own && !matches!(looking.own, Some(Err(_)));
        let Some(way) = self.plc_link.opc_ua.clone().filter(|_| !is_known) else { return };
        if self.ask_beside(move || Came::Own(way.own_certificate())) {
            let looking = &mut self.plc_link.looking;
            (looking.asked_own, looking.own) = (true, None);
        }
    }

    /// Makes the names ready that the PLC lists.
    pub(super) fn index_names(&mut self, list: Arc<[Variable]>) {
        let looking = &self.plc_link.looking;
        let is_same = |was: &Arc<[Variable]>| Arc::ptr_eq(was, &list) || was[..] == list[..];
        if looking.indexed.as_ref().is_some_and(is_same) {
            return;
        }
        let made = list.clone();
        if self.ask_beside(move || Came::Indexed(Arc::new(PlcNames::of(list)))) {
            self.plc_link.looking.indexed = Some(made);
        }
    }

    /// Takes what came since the last frame.
    pub(super) fn take_answers(&mut self, ctx: &eframe::egui::Context) {
        let at = self.plc_link.kept.address();
        let looking = &mut self.plc_link.looking;
        for (_, came) in looking.jobs.take_any() {
            match came {
                Ok(Came::Here(here)) => looking.here = Some(here),
                Ok(Came::Server(server)) => looking.server = server,
                Ok(Came::Own(own)) => looking.own = Some(own),
                // One that was made for a list that is not wanted any more is dropped.
                Ok(Came::Indexed(names)) if looking.indexed.as_ref().is_some_and(|of| Arc::ptr_eq(of, names.list())) => {
                    looking.last = at.clone().map(|at| (at, names.clone()));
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
        let plc = &self.plc_link;
        let last = plc.looking.last.as_ref().filter(|(at, _)| Some(at) == plc.kept.address().as_ref());
        plc.looking.names.clone().or_else(|| last.map(|(_, names)| names.clone()))
    }

    /// The names of the PLC that is connected. `None`: they were not read yet.
    pub(super) fn plc_names(&self) -> Option<Arc<PlcNames>> {
        self.plc_link.looking.names.clone()
    }
}
