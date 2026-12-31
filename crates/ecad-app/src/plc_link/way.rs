//! What the program brings for the link to a PLC: a way to one, and what is known of this computer. The app knows no PLC of its own.

use ecad_engine::simulation::plc::Join;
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
