//! What a way to a PLC must offer, and what can go wrong on it.
//!
//! # Semantics
//! - A [`PlcDriver`] connects to one approved address. All that is done to the PLC goes through the [`PlcConnection`] it returns, and no call
//!   of that takes an address.
//! - A connection reads the state, lists the names, reads and writes. It can't start, stop, reset or load the PLC.
//! - **Looking needs no approval,** because it can't write: [`PlcDriver::look`] takes any address and returns a [`PlcReader`], which has no
//!   call that writes. There is no way from a reader to a connection:
//!   ```compile_fail,E0599
//!   use ecad_plc_link::plc::{PlcConnection, PlcReader};
//!   fn write_through(reader: &mut dyn PlcReader) {
//!       let _ = reader.write(&[]);
//!   }
//!   ```
//! - **Every call ends in bounded time.** A driver has a limit for each request and answers [`Trouble::GoneAway`] when it passes.
//! - A read or a write is of many names in one go, and fails as a whole: after any [`Trouble`] the connection is dropped and made again. Some
//!   of the values of a write that failed may have reached the PLC.
//! - A PLC can have variables that count the cycles of its program ([`PlcReader::cycles`]). Which they are only the driver knows.
//! - The driver compares name, type and size with the PLC before it writes. A PLC can take a value that is too short and change only
//!   half of what is there, so it is not left to the PLC to refuse.

use std::time::Duration;

use crate::access::{Security, ServerCertificate};
use crate::address::{Address, Approved};
use crate::value::{Value, ValueType};

/// A way to a PLC.
pub trait PlcDriver: Send {
    /// Connects to that PLC.
    ///
    /// # Errors
    /// The [`Trouble`] that kept it from connecting.
    fn connect(&mut self, to: &Approved) -> Result<Box<dyn PlcConnection>, Trouble>;

    /// Connects to a PLC only to read from it. Nobody has to have approved it.
    ///
    /// # Errors
    /// The [`Trouble`] that kept it from connecting.
    fn look(&mut self, at: Address) -> Result<Box<dyn PlcReader>, Trouble>;
}

/// A connection to one PLC that can only read. Dropping it ends it.
pub trait PlcReader {
    /// What the PLC is doing.
    ///
    /// # Errors
    /// The [`Trouble`] that kept it from answering.
    fn state(&mut self) -> Result<PlcState, Trouble>;

    /// The names the PLC has now: each element of an array and each member of a structure by its full name.
    ///
    /// # Errors
    /// The [`Trouble`] that kept it from answering.
    fn names(&mut self) -> Result<Vec<Variable>, Trouble>;

    /// A number for the program that is loaded: another one when its names or types can be others.
    ///
    /// # Errors
    /// The [`Trouble`] that kept it from answering.
    fn program(&mut self) -> Result<u64, Trouble>;

    /// The values of these names, in the same order. Each name is spelled as [`names`](Self::names) last listed it.
    ///
    /// # Errors
    /// The first [`Trouble`] with any of them.
    fn read(&mut self, wanted: &[Channel]) -> Result<Vec<Value>, Trouble>;

    /// The names under which such a PLC tells the cycles of its program. `None`: it has none. The PLC may lack the names all the same.
    fn cycles(&self) -> Option<CycleNames> {
        None
    }
}

/// A connection to one approved PLC, that writes too.
pub trait PlcConnection: PlcReader {
    /// Writes these values. Each name is spelled as [`names`](PlcReader::names) last listed it.
    ///
    /// # Errors
    /// The first [`Trouble`] with any of them.
    fn write(&mut self, values: &[Assignment]) -> Result<(), Trouble>;
}

/// The variables that tell how the program of a PLC cycles. Both are `UDINT`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleNames {
    /// How many cycles there were. It goes on from zero after its largest number.
    pub count: String,
    /// How long one cycle is meant to take.
    pub length: String,
    /// What a length of one stands for.
    pub unit: Duration,
}

/// What a PLC is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlcState {
    /// Its program runs.
    Running,
    /// Its program is stopped.
    Stopped,
    /// It is being set up and runs no program.
    Config,
    /// The PLC is there, and has no program at this address.
    NoProgram,
    /// Something else, by the number the PLC gives it.
    Other(u16),
}

/// A variable the PLC has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// Its full name.
    pub name: String,
    /// What it holds.
    pub kind: VariableKind,
    /// How many bytes it takes.
    pub size: u32,
    /// Whether it is a constant, which can't be written.
    pub constant: bool,
    /// Whether the PLC lets it be read and not written. A constant is said to be one instead.
    pub read_only: bool,
}

/// What a variable holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariableKind {
    /// A type that can be used.
    Usable(ValueType),
    /// Any other type, by its name in the PLC.
    NotUsable(String),
}

/// A name to read or write, and the type it is expected to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    /// The full name in the PLC.
    pub name: String,
    /// The type.
    pub kind: ValueType,
}

impl Channel {
    /// A name with its type.
    pub fn new(name: impl Into<String>, kind: ValueType) -> Channel {
        Channel { name: name.into(), kind }
    }
}

/// A name to read or write, and the types it may have. The one it has in the PLC is used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// The full name in the PLC.
    pub name: String,
    /// The types.
    pub kinds: Vec<ValueType>,
}

impl From<Channel> for Wanted {
    fn from(channel: Channel) -> Wanted {
        Wanted { name: channel.name, kinds: vec![channel.kind] }
    }
}

/// A name and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Assignment {
    /// The full name in the PLC.
    pub name: String,
    /// The value.
    pub value: Value,
}

impl Assignment {
    /// A name with its value.
    pub fn new(name: impl Into<String>, value: Value) -> Assignment {
        Assignment { name: name.into(), value }
    }
}

/// What went wrong on the way to a PLC, with what a person can do about it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Trouble {
    /// The program that carries the messages is not on this computer.
    #[error("TwinCAT was not found on this computer (looked for {looked_for}): install it, or connect from a computer that has it")]
    NotInstalled {
        /// The file or setting that was looked for.
        looked_for: String,
    },
    /// The program that carries the messages is on this computer and does not run.
    #[error("TwinCAT is on this computer but does not answer: start its system service, then connect again")]
    NotStarted,
    /// Nothing on this computer knows the way to that address.
    #[error("no way to {0}: check that the PLC is on, that the address is right, and that it is in the list of routes on this computer")]
    NoRoute(Address),
    /// The PLC answers, and its program does not run.
    #[error("{}", .0.what_to_do())]
    NotRunning(PlcState),
    /// The PLC has no variable of that name.
    #[error("the PLC has no variable {0}: check its spelling, or pick it from the list")]
    NoSuchName(String),
    /// The variable is of another type.
    #[error("{name} is {found} in the PLC, not {wanted}: change the type here or in the program")]
    WrongType {
        /// The name.
        name: String,
        /// The type it was expected to have.
        wanted: ValueType,
        /// The type it has.
        found: String,
    },
    /// The program was loaded again or restarted, so what was known of it holds no more.
    #[error("the program of the PLC was changed or restarted: its names are looked up again")]
    ProgramChanged,
    /// No answer came in time.
    #[error("the PLC stopped answering: check that it is on and that the network is connected")]
    GoneAway,
    /// The server shows a certificate that nobody has said yes to.
    #[error("the server is not known here ({}): compare its fingerprint {} with the one the PLC shows, then trust it", .0.name, .0.fingerprint_lines().join(":"))]
    UnknownServer(Box<ServerCertificate>),
    /// The server does not trust ECADCraft yet.
    #[error("the server does not trust the certificate of ECADCraft: trust it in the software of the PLC, then connect again")]
    NotTrustedThere,
    /// The server does not take the login.
    #[error("the server did not take the login: check the user name and the password")]
    LoginRefused,
    /// The server lets nobody in without a login.
    #[error("the server wants a login: choose a user name and type its password")]
    WantsLogin,
    /// The server has no connection with that protection.
    #[error("the server does not offer this kind of connection: choose another, or switch it on in the server")]
    NotOffered {
        /// What was asked for.
        wanted: Security,
        /// What it offers of those known here.
        offers: Vec<Security>,
    },
    /// ECADCraft's own certificate can't be made or read.
    #[error("the certificate of ECADCraft can't be used ({0}): check that its folder can be written to")]
    NoCertificate(String),
    /// The PLC did not take or give a value.
    #[error("the PLC refused {name} ({why}): check in the PLC whether it can be read and written, and which values it takes")]
    Refused {
        /// The name of the variable.
        name: String,
        /// What the PLC said.
        why: String,
    },
    /// An answer that is not known here.
    #[error("the PLC gave an answer that is not understood ({0}): connect again, and look the answer up if it stays")]
    NotUnderstood(String),
}

impl Trouble {
    /// Whether only a person can put it right. It is not tried again by itself then.
    pub fn needs_a_person(&self) -> bool {
        match self {
            Trouble::UnknownServer(_)
            | Trouble::NotTrustedThere
            | Trouble::LoginRefused
            | Trouble::WantsLogin
            | Trouble::NotOffered { .. }
            | Trouble::NoCertificate(_) => true,
            Trouble::NotInstalled { .. }
            | Trouble::NotStarted
            | Trouble::NoRoute(_)
            | Trouble::NotRunning(_)
            | Trouble::NoSuchName(_)
            | Trouble::WrongType { .. }
            | Trouble::ProgramChanged
            | Trouble::GoneAway
            | Trouble::Refused { .. }
            | Trouble::NotUnderstood(_) => false,
        }
    }
}

impl PlcState {
    fn what_to_do(self) -> String {
        match self {
            PlcState::Running => "the program of the PLC runs".to_owned(),
            PlcState::Stopped => "the program of the PLC is stopped: start it from its own tool".to_owned(),
            PlcState::Config => "the PLC is in config mode: switch it to run mode from its own tool".to_owned(),
            PlcState::NoProgram => "the PLC has no program at this port: check the port, and that the program is loaded and licensed".to_owned(),
            PlcState::Other(number) => format!("the program of the PLC does not run (state {number}): look at it with its own tool"),
        }
    }
}
