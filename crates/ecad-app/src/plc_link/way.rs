//! What the program brings for the link to a PLC: the ways to one, and what is known of this computer. The app knows no PLC of its own.
//!
//! # Semantics
//! - There are two ways, to a TwinCAT ([`PlcWay`]) and to an OPC UA server ([`OpcUaWay`]), each handed in where the program has it. **Whether there is the
//!   second is all that the app goes by:** Setup, About and what is said of a kept address ask that alone ([`crate::shell::app::App::has_opc_ua`]).
//! - Where servers that are trusted and ECADCraft's own certificate are kept is the program's to know.

use ecad_engine::simulation::plc::Join;
use ecad_plc_link::access::{Access, NotKept, ServerCertificate};
use ecad_plc_link::address::{Address, Approved};
use ecad_plc_link::plan::Timing;
use ecad_plc_link::plc::{PlcDriver, Trouble};
use ecad_plc_link::session::NoThread;
use ecad_plc_link::watch::Watch;

/// A way to a PLC, handed in by the program as it starts ([`crate::shell::app::App::set_plc_way`]). Without one Setup says what is missing.
pub trait PlcWay: Send + Sync {
    /// A new driver. Making it does nothing yet.
    fn driver(&self) -> Box<dyn PlcDriver>;

    /// What is known of this computer. It reads, and may take a while: it is never asked on the window's thread.
    fn here(&self) -> ThisComputer;

    /// Begins to look at the PLC at `at`.
    ///
    /// # Errors
    /// The computer gives no thread.
    fn watch(&self, at: Address) -> Result<Watch, NoThread> {
        Watch::start(self.driver(), at, Timing::default(), ecad_engine::simulation::plc::clock())
    }

    /// What a trial is joined to `to` with: the usual timing and the clock of the computer.
    fn join(&self, to: Approved) -> Join {
        Join::new(self.driver(), to)
    }
}

/// The way to the OPC UA server of a PLC, handed in by a program that was built with it ([`crate::shell::app::App::set_opc_ua_way`]).
pub trait OpcUaWay: Send + Sync {
    /// A new driver that connects as `access` says. Making it does nothing yet.
    fn driver(&self, access: Access) -> Box<dyn PlcDriver>;

    /// ECADCraft's own certificate, made where there is none yet. It takes a while: it is never asked on the window's thread.
    ///
    /// # Errors
    /// Why it can't be made or read.
    fn own_certificate(&self) -> Result<OwnCertificate, NotKept>;

    /// Keeps on this computer that a person trusts the server that shows `shown`.
    ///
    /// # Errors
    /// Why it can't be kept.
    fn trust(&self, shown: &ServerCertificate) -> Result<(), NotKept>;

    /// The address of an OPC UA server that answers on this computer, if one does. It takes a moment: it is never asked on the window's thread.
    fn here(&self) -> Option<String> {
        None
    }

    /// Begins to look at the server at `at`.
    ///
    /// # Errors
    /// The computer gives no thread.
    fn watch(&self, at: Address, access: Access) -> Result<Watch, NoThread> {
        Watch::start(self.driver(access), at, Timing::default(), ecad_engine::simulation::plc::clock())
    }

    /// What a trial is joined to `to` with.
    fn join(&self, to: Approved, access: Access) -> Join {
        Join::new(self.driver(access), to)
    }
}

/// The certificate by which a server knows ECADCraft on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnCertificate {
    /// The name that a server lists it by.
    pub name: String,
    /// It as a file has it (DER). The key is no part of it.
    pub der: Vec<u8>,
}

/// This computer, as a PLC has to know it for a route back to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThisComputer {
    /// Its name. `None`: it is not known.
    pub name: Option<String>,
    /// Its addresses in the network, that of the usual way out first.
    pub ips: Vec<[u8; 4]>,
    /// Its AMS NetId, or why it is not known.
    pub net_id: Result<[u8; 6], Trouble>,
    /// The runtimes of a PLC that are set up on it, whether they run or not.
    pub runtimes: Vec<Runtime>,
}

/// A runtime of a PLC on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runtime {
    pub name: String,
    pub net_id: [u8; 6],
}
