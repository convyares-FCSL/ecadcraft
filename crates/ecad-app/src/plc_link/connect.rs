//! **Connect** and **Disconnect**: whether the PLC is there.
//!
//! # Semantics
//! - A connection only looks ([`ecad_plc_link::watch`]): it tells whether the program runs, and its names, and has them again when the program is another.
//!   It rests while the trial is joined, whose own link tells the same.
//! - What only a person can put right ends it, and stays said until it is connected again. A server that nobody has said yes to is asked about first, and is
//!   connected to as soon as it is trusted.
//! - It is of one project and one address, and ends with either. Until then it stays, whatever workspace is shown.

use ecad_plc_link::access::ServerCertificate;
use ecad_plc_link::plc::Trouble;
use ecad_plc_link::session::{NoThread, Standing};
use ecad_plc_link::watch::{Seen, Watch};
use ecad_text_macros::tr;
use eframe::egui;

use super::LOOKS;
use crate::shell::app::App;

/// How often a frame looks how it stands, once it does.
const TELLS: std::time::Duration = std::time::Duration::from_millis(500);

/// A PLC that is connected.
pub(super) struct Connection {
    watch: Watch,
    /// The project it was connected for.
    of: Option<String>,
    /// The names are to be matched as soon as they are there.
    pub(super) is_to_match: bool,
    /// Only a person can go on: it is not connected, and what it was is still said.
    pub(super) is_over: bool,
}

impl super::PlcLink {
    /// Whether the names are matched as soon as they are there.
    pub(super) fn is_matching(&self) -> bool {
        self.connection.as_ref().is_some_and(|connection| connection.is_to_match)
    }
}

impl App {
    /// Connects to the PLC at the address that is set. With none it leads to Setup.
    pub(super) fn connect_plc(&mut self) {
        self.plc_link.kept = self.plc_kept();
        let (Ok(way), Some(at)) = (self.plc_link.reach(), self.plc_link.kept.address()) else {
            self.open_plc_setup(false);
            return;
        };
        if self.is_plc_connected() {
            return;
        }
        match way.watch(at) {
            Ok(watch) => {
                let of = self.project_key();
                let plc = &mut self.plc_link;
                plc.seen = Some(watch.latest());
                plc.connection = Some(Connection { watch, of, is_to_match: true, is_over: false });
                plc.now.clear();
            }
            Err(NoThread) => self.refuse(tr!("simulation.plc.link"), tr!("simulation.plc.no_thread").to_string(), None),
        }
    }

    /// Ends the connection. What was written goes back to 0 beside this, and what the PLC worked in the drawing is off. The trial goes on.
    pub(super) fn disconnect_plc(&mut self) {
        self.trial_mut(ecad_engine::project::Project::disconnect_plc);
        self.forget_connection();
        self.read_plc();
    }

    /// Keeps that the person trusts the server that shows `shown`, and connects to it.
    pub(super) fn trust_server(&mut self, shown: &ServerCertificate) {
        let Some(way) = self.plc_link.opc_ua.clone() else { return };
        if let Err(why) = way.trust(shown) {
            self.refuse(tr!("simulation.plc.link"), tr!("simulation.plc.opcua.not_kept", why = why.to_string()), None);
            return;
        }
        self.plc_link.connection = None;
        self.connect_plc();
    }

    /// Forgets the password when another project is shown.
    pub(super) fn keep_password_to_its_project(&mut self) {
        let Some((of, _)) = &self.plc_link.password else { return };
        let of = of.clone();
        if !self.project_open() || self.project_key().is_some_and(|now| now != of) {
            self.plc_link.password = None;
        }
    }

    /// Drops what is known of the PLC.
    fn forget_connection(&mut self) {
        let plc = &mut self.plc_link;
        (plc.connection, plc.seen, plc.wants_live, plc.is_held, plc.told) = (None, None, false, false, None);
        (plc.notice, plc.followed) = (None, None);
        plc.now.clear();
        plc.looking.forget_names();
    }

    /// Ends a connection of a project that is shown no more. Closing that has ended the link to the PLC.
    pub(super) fn keep_plc_to_its_project(&mut self) {
        let Some(connection) = &self.plc_link.connection else { return };
        let of = connection.of.clone();
        // A project that is busy does not say its name.
        if !self.project_open() || self.project_key().is_some_and(|now| Some(now) != of) {
            self.forget_connection();
        }
    }

    /// Reads how the connection stands.
    pub(super) fn connection_goes_on(&mut self, ctx: &egui::Context) {
        let plc = &mut self.plc_link;
        let is_joined = plc.status.is_some();
        let Some(connection) = plc.connection.as_mut().filter(|connection| !connection.is_over) else { return };
        connection.watch.rest(is_joined);
        if is_joined {
            return;
        }
        let seen = connection.watch.latest();
        let names = seen.names.clone();
        plc.seen = Some(seen);
        let is_over = matches!(&plc.seen, Some(Seen { standing: Standing::Broken(why), .. })
            if why.needs_a_person() && !matches!(why, Trouble::UnknownServer(_)));
        if is_over {
            connection.is_over = true;
            return;
        }
        ctx.request_repaint_after(if plc.is_there() { TELLS } else { LOOKS });
        if let Some(names) = names {
            self.index_names(names);
        }
    }
}
