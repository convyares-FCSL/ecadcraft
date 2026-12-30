//! twincat-ads: reading and writing the variables of a TwinCAT PLC by name, through the library that TwinCAT installs on Windows.
//!
//! # Semantics
//! - **TwinCAT is looked for when it is asked for** ([`TwinCat::find`]), never at the start of a program. Without it, and on any other
//!   system than Windows, everything builds and runs and [`NotFound`] says what is missing.
//! - **One file is loaded, by its full path:** `Common64\TcAdsDll.dll` in the folder that TwinCAT's own entry in the registry names. No search
//!   path, environment variable or working folder has a say in it.
//! - **A [`Connection`] reads the state, lists the variables, and reads and writes them by name.** It has no call that starts, stops, resets or
//!   loads a PLC, and none that takes a bare address in its memory.
//! - **Every call ends in bounded time,** the limit given to [`TwinCat::connect`].
//! - **One thread owns a connection:** it can't be sent to another.
//! - What a PLC or the library answers is checked before it is used, and an error it gives is a [`Fault`], never a panic.
//!
//! All `unsafe` code is in the module `dll`, and nothing outside it can break what that code relies on.
//!
//! Excluded: which PLC may be written to and which names. The caller decides that; this crate knows nothing of ECADCraft.
//!
//! # Example
//! ```no_run
//! use std::time::Duration;
//! use twincat_ads::{AmsAddress, TwinCat};
//!
//! let twincat = TwinCat::find()?;
//! let mut plc = twincat.connect(AmsAddress { net_id: [10, 0, 0, 1, 1, 1], port: 851 }, Duration::from_secs(2))?;
//! plc.write(&[("GVL.start", &[1])])?;
//! let level = plc.read(&[("GVL.level", 2)])?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod connection;
#[cfg(windows)]
mod dll;
#[cfg(not(windows))]
mod elsewhere;
#[cfg(windows)]
mod installed;
mod variables;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub use connection::{AmsAddress, Connection, Fault, State};
pub use variables::{Elementary, Kind, Variable};

#[cfg(windows)]
use dll::{Dll, local_net_id, open};
#[cfg(not(windows))]
use elsewhere::{Dll, library, local_net_id, open};
#[cfg(windows)]
use installed::library;

/// The TwinCAT of this computer, with its library loaded.
pub struct TwinCat {
    dll: Arc<Dll>,
}

/// Why there is no TwinCAT to use.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotFound {
    /// The program runs on another system than Windows.
    #[error("TwinCAT runs on Windows only")]
    NotWindows,
    /// Windows knows of no TwinCAT 3.
    #[error("the entry {0} is not in the registry of Windows")]
    NoEntry(&'static str),
    /// The library is not where TwinCAT says, or is not one that can be used.
    #[error("the file {} is missing or can't be used", .0.display())]
    NoLibrary(PathBuf),
}

impl TwinCat {
    /// Looks for TwinCAT on this computer and loads its library.
    ///
    /// # Errors
    /// [`NotFound`] when it is not there.
    pub fn find() -> Result<TwinCat, NotFound> {
        library().map(|dll| TwinCat { dll })
    }

    /// The AMS NetId of this computer, by which a PLC knows it: a route back to this computer is made with it.
    ///
    /// # Semantics
    /// The router of TwinCAT on this computer tells it, within `limit`. No PLC is asked, and nothing is changed. Where there is no TwinCAT,
    /// [`TwinCat::find`] has said so already.
    ///
    /// # Errors
    /// [`Fault::NoRouter`] when TwinCAT is installed and does not run.
    pub fn local_net_id(&self, limit: Duration) -> Result<[u8; 6], Fault> {
        local_net_id(&self.dll, milliseconds(limit))
    }

    /// Opens a connection to that program. Nothing is sent yet, so a PLC that is not there shows at the first call.
    ///
    /// # Semantics
    /// Each request to the PLC ends within `limit`, which is taken in whole milliseconds and at least one.
    ///
    /// # Errors
    /// [`Fault::NoRouter`] when TwinCAT does not run on this computer.
    pub fn connect(&self, to: AmsAddress, limit: Duration) -> Result<Connection, Fault> {
        Ok(Connection::new(open(&self.dll, to.net_id, milliseconds(limit))?, to.port))
    }
}

fn milliseconds(limit: Duration) -> i32 {
    i32::try_from(limit.as_millis()).unwrap_or(i32::MAX).max(1)
}
