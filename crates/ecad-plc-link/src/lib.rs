//! ecad-plc-link: talking to a PLC by the names of its variables, so that a circuit being tried can play the machine for a real program.
//!
//! # Semantics
//! - **A way to a PLC** is a [`plc::PlcDriver`]: it connects to one address and hands back a [`plc::PlcConnection`], which tells the state of
//!   the PLC, lists its names, reads many and writes many. This crate holds no such way for a real PLC, only what one must offer.
//! - **A session** ([`session::Session`]) works a connection on a thread of its own: it writes the values it was last given, reads the names
//!   it was asked to read, and starts over when anything goes wrong. The caller hands in values and takes the latest answer, and never waits.
//! - **A watch** ([`watch::Watch`]) keeps a connection that only looks: whether the program runs, and the names it has now. It reads no value.
//! - **Nothing is written to a PLC that a person did not approve.** A connection is made only to an [`address::Approved`] address, and
//!   writing takes no address at all, so there is no way to say another one. Whoever only looks ([`plc::PlcDriver::look`]) needs no approval
//!   and gets a [`plc::PlcReader`], which can't write.
//! - **Only listed names are written,** and nothing here can start, stop, reset or load a PLC: a connection has no such call.
//! - **A name is kept, never a handle.** A handle is void after the PLC restarts, so names are looked up again at each connection.
//! - **A session can take back what it wrote:** its last round writes 0 or FALSE to every name it wrote ([`session::Session::end`]).
//! - **A password goes only where nobody can read it** ([`access::Access`]), and is kept nowhere.
//! - **What a person has to settle is not tried again** ([`plc::Trouble::needs_a_person`]): a wrong password sent every two seconds locks an account.
//! - The speed of the PLC is measured by its own count of cycles, where it has one ([`pace`]).
//! - Values are typed ([`value::Value`]). A number that does not fit its type is refused, never cut.
//! - It reads no clock: the time comes from the caller ([`time::Time`]).
//!
//! It contains **no** UI, **no** OS access (no files, network, clock or environment) and knows nothing of a project or its drawing.
//!
//! Excluded: which channel of the drawing goes with which name, and the way to a real PLC.
//!
//! # Example
//! ```
//! use ecad_plc_link::{address::{Address, Approved}, fake::{FakePlc, FakeTime}, plan::{Plan, Sending, Timing}, plc::{Assignment, Channel}};
//! use ecad_plc_link::{session::Session, value::{Value, ValueType}};
//!
//! let time = FakeTime::new();
//! let plc = FakePlc::new(&time);
//! plc.add("GVL.start", Value::Bool(false));
//! plc.add("GVL.level", Value::Int(7));
//!
//! let address: Address = "10.0.0.1.1.1:851".parse()?;
//! let approved = Approved::by_person(address, "10.0.0.1.1.1:851")?;
//! let plan = Plan::new(
//!     vec![Channel::new("GVL.start", ValueType::Bool)],
//!     vec![Channel::new("GVL.level", ValueType::Int)],
//!     Timing::default(),
//!     Sending::Changes,
//! )?;
//! let session = Session::start(Box::new(plc.clone()), approved, plan, Box::new(time.clone()))?;
//! session.give(&[Assignment::new("GVL.start", Value::Bool(true))])?;
//! assert!(time.step() && time.step());
//! assert_eq!(plc.value("GVL.start"), Some(Value::Bool(true)));
//! assert_eq!(session.latest().values, [Assignment::new("GVL.level", Value::Int(7))]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod access;
pub mod address;
pub mod fake;
pub mod pace;
pub mod plan;
pub mod plc;
pub mod session;
pub mod time;
pub mod value;
pub mod watch;
