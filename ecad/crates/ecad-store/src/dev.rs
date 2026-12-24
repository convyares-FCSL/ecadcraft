//! What only tests and dev tools build (feature `fault-injection`): never part of the product, where the places that
//! ask for a simulated fault find none (`fault`).
//!
//! - [`power`]: a redb storage backend that simulates power loss (reordered and torn writes since the last
//!   flush), for the project file's crash tests.
//! - [`drive`]: a folder that behaves as a network drive: it goes and comes back, and may not flush folders.

#[cfg(feature = "fault-injection")]
pub mod drive;
#[cfg(feature = "fault-injection")]
pub mod power;

#[cfg(feature = "fault-injection")]
pub(crate) use drive as fault;
#[cfg(not(feature = "fault-injection"))]
#[path = "dev/no_fault.rs"]
pub(crate) mod fault;
