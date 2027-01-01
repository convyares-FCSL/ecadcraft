//! ecad-opcua: the way to the OPC UA server of a PLC, for a session of `ecad-plc-link`.
//!
//! # Semantics
//! - [`OpcUaDriver`] is a [`PlcDriver`](ecad_plc_link::plc::PlcDriver) over the library `async-opcua`. Its calls are plain ones that end in bounded
//!   time: the library runs on a thread of its own, one for each connection, and nothing async is seen outside.
//! - **A panic of the library** stays on that thread, and is a lost link
//!   ([`Trouble::GoneAway`](ecad_plc_link::plc::Trouble::GoneAway)) here.
//! - **A server is trusted by a person.** One whose certificate is not trusted yet ([`Keeper::is_trusted`]) is asked about first, before ECADCraft shows
//!   its own. A connection that is not protected shows no certificate, and nobody knows who answers.
//! - **ECADCraft's own certificate** ([`Identity`]) is asked for ([`Keeper::identity`]) only when a protected connection is made.
//! - **The library does not connect again by itself.** The session of `ecad-plc-link` alone decides that.
//! - **A variable is known by its path** from the folder Objects on, by the browse names on the way: `PLC_1.GVL_IO.diPumpRuns`. Where there are several
//!   ways to one, the shortest counts, then the first by the alphabet, so that the name is the same at each connection. Two variables of one name can't be used.
//!   Behind the name is the node, with the address of its namespace: the number of a namespace can be another after a restart.
//! - Each element of an array is a variable. Text, times, structures as a whole and whatever has no fixed size are listed as not usable.
//! - **Whether the program runs** the standard does not tell, only whether the server does. A variable that the program keeps changing
//!   ([`Access::shows_run`](ecad_plc_link::access::Access::shows_run)) tells: where it stands still for [`STANDS_STILL`] the program is
//!   [`Stopped`](ecad_plc_link::plc::PlcState::Stopped), also after connecting again. It does not tell its cycles, so its speed is not known.
//!
//! Excluded: where certificates are kept, which the caller knows, and which names may be written, which `ecad-plc-link` sees to.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod connection;
mod here;
mod identity;
mod names;
mod own_thread;
mod pulse;
mod trouble;

pub use connection::{Keeper, OpcUaDriver};
pub use here::{greets, here};
pub use identity::Identity;
pub use pulse::STANDS_STILL;
