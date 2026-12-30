//! A connection to one program of a PLC: its state, its variables, and their values by name.
//!
//! # Semantics
//! - A value is found by a handle the PLC gives for a name. Handles are kept inside the connection and given back when it is dropped, so a
//!   caller only ever says names, and a handle of one PLC can't be used on another.
//! - A PLC takes a value that is too short and changes half of a variable. So the size of a name is asked for with its handle, and a value of
//!   another size is refused here.
//! - Many names go in one request, up to [`AT_ONCE`].

use std::collections::{BTreeSet, HashMap};

use crate::variables::{self, Variable};

/// The most names in one request, which is what Beckhoff advises.
const AT_ONCE: usize = 500;
/// The most bytes in one request or its answer. The list of names of a very large program stays far below it.
pub(crate) const LARGEST: u32 = 64 << 20;
/// The port at which the system of a TwinCAT answers, as opposed to a program in it.
const SYSTEM_PORT: u16 = 10_000;

/// Groups of the ADS interface.
mod group {
    pub(super) const HANDLE_BY_NAME: u32 = 0xF003;
    pub(super) const VALUE_BY_HANDLE: u32 = 0xF005;
    pub(super) const RELEASE_HANDLE: u32 = 0xF006;
    pub(super) const PLACE_BY_NAME: u32 = 0xF007;
    pub(super) const VERSION: u32 = 0xF008;
    pub(super) const SYMBOLS: u32 = 0xF00B;
    pub(super) const TYPES: u32 = 0xF00E;
    pub(super) const LIST_SIZES: u32 = 0xF00F;
    pub(super) const MANY_READ: u32 = 0xF080;
    pub(super) const MANY_WRITE: u32 = 0xF081;
    pub(super) const MANY_READ_WRITE: u32 = 0xF082;
}

/// Where a program is: the AMS NetId of the PLC and the port of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AmsAddress {
    /// The AMS NetId.
    pub net_id: [u8; 6],
    /// The port.
    pub port: u16,
}

/// What a program is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// It runs.
    Run,
    /// It is stopped.
    Stop,
    /// The PLC is in config mode, where no program runs.
    Config,
    /// The PLC is there, with no program at this port.
    NoProgram,
    /// Another state, by its number.
    Other(u16),
}

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// TwinCAT does not run on this computer, or has ended.
    #[error("TwinCAT does not run on this computer")]
    NoRouter,
    /// No route leads to that NetId.
    #[error("no route to the PLC")]
    NoMachine,
    /// The PLC has nothing at that port.
    #[error("nothing answers at that port of the PLC")]
    NoPort,
    /// The PLC did not answer within the limit.
    #[error("the PLC did not answer in time")]
    TimedOut,
    /// The PLC has no variable of that name.
    #[error("the PLC has no variable {0}")]
    NoSuchName(String),
    /// The PLC was restarted or its program loaded again since the connection was made. A new connection is needed.
    #[error("the program of the PLC was changed or restarted")]
    Restarted,
    /// The variable has another size than the value.
    #[error("{name} takes {has} bytes in the PLC, not {asked}")]
    OtherSize {
        /// The name.
        name: String,
        /// The size of the value.
        asked: usize,
        /// The size in the PLC.
        has: usize,
    },
    /// Another error, by the number ADS gives it.
    #[error("ADS error 0x{number:X}{}", .name.as_ref().map(|name| format!(" for {name}")).unwrap_or_default())]
    Number {
        /// The number.
        number: u32,
        /// The variable it is about, if it is about one.
        name: Option<String>,
    },
    /// This part of an answer is not as it should be.
    #[error("{0} is not as it should be")]
    NotUnderstood(&'static str),
    /// A request or its answer would be larger than is allowed here.
    #[error("the request is too large")]
    TooLarge,
}

impl Fault {
    /// What the number of an error means. `name` is the variable it is about.
    pub(crate) fn from_number(number: u32, name: Option<&str>) -> Fault {
        match (number, name) {
            (0x6, _) => Fault::NoPort,
            (0x7, _) => Fault::NoMachine,
            (0x710, Some(name)) => Fault::NoSuchName(name.to_owned()),
            (0x711, _) => Fault::Restarted,
            (0x745, _) => Fault::TimedOut,
            // The port at the router is closed, or the router has gone.
            (0x748 | 0x1861 | 0x274D, _) => Fault::NoRouter,
            (number, name) => Fault::Number { number, name: name.map(str::to_owned) },
        }
    }
}

/// The few requests a connection is made of, to any port of one PLC. TwinCAT's library makes them; a test answers them itself.
pub(crate) trait Wire {
    /// The number of the state of what is at that port.
    fn state(&mut self, port: u16) -> Result<u16, Fault>;
    /// Reads at most `length` bytes.
    fn read(&mut self, port: u16, group: u32, offset: u32, length: u32) -> Result<Vec<u8>, Fault>;
    /// Sends `sent` and reads at most `length` bytes back.
    fn read_write(&mut self, port: u16, group: u32, offset: u32, length: u32, sent: &[u8]) -> Result<Vec<u8>, Fault>;
}

/// A connection to one program of a PLC. Dropping it ends it.
///
/// # Semantics
/// One thread owns it. Beckhoff's documentation promises a port to each thread and says nothing of one port in several, so a connection can't
/// be sent to another thread:
/// ```compile_fail,E0277
/// fn sent<T: Send>() {}
/// sent::<twincat_ads::Connection>();
/// ```
pub struct Connection {
    /// Not `Send`, and so neither is the connection.
    wire: Box<dyn Wire>,
    port: u16,
    /// The names looked up so far.
    held: HashMap<String, Held>,
    /// Every handle to give back.
    handles: Vec<u32>,
}

/// What is known of a name on this connection.
#[derive(Clone, Copy)]
struct Held {
    handle: u32,
    size: usize,
}

/// One part of a request for many: the group, the bytes to read and the bytes to send.
struct Part {
    group: u32,
    reads: u32,
    sends: Vec<u8>,
}

impl Connection {
    pub(crate) fn new(wire: Box<dyn Wire>, port: u16) -> Connection {
        Connection { wire, port, held: HashMap::new(), handles: Vec::new() }
    }

    /// What the program is doing.
    ///
    /// # Errors
    /// The [`Fault`] that kept the PLC from answering.
    pub fn state(&mut self) -> Result<State, Fault> {
        let number = match self.wire.state(self.port) {
            // A plain task gives no state of its own, and in config mode the port is not there at all. The system tells which it is.
            Ok(0) => self.wire.state(SYSTEM_PORT)?,
            Err(Fault::NoPort) => match self.wire.state(SYSTEM_PORT) {
                Ok(system @ (15 | 16)) => system,
                Ok(_) | Err(Fault::NoPort) => return Ok(State::NoProgram),
                Err(fault) => return Err(fault),
            },
            own => own?,
        };
        Ok(match number {
            5 => State::Run,
            6 => State::Stop,
            15 | 16 => State::Config,
            other => State::Other(other),
        })
    }

    /// The variables the program has now, each element of an array and each member of a structure by its full name.
    ///
    /// # Errors
    /// The [`Fault`] that kept the PLC from answering, or [`Fault::NotUnderstood`] when the list is broken.
    pub fn variables(&mut self) -> Result<Vec<Variable>, Fault> {
        let sizes = self.wire.read(self.port, group::LIST_SIZES, 0, 64)?;
        let (symbols, types) = number(&sizes, 4).zip(number(&sizes, 12)).ok_or(Fault::NotUnderstood("the size of the list of names"))?;
        let types = self.whole(group::TYPES, types)?;
        let symbols = self.whole(group::SYMBOLS, symbols)?;
        variables::variables(&symbols, &types).ok_or(Fault::NotUnderstood("the list of names"))
    }

    /// What tells one list of names from another: the version of the list, where the PLC counts it, and the sizes of the list. It costs two short
    /// requests, whatever the size of the program.
    ///
    /// # Errors
    /// The [`Fault`] that kept the PLC from answering.
    pub fn version(&mut self) -> Result<(u8, Vec<u8>), Fault> {
        let version = match self.wire.read(self.port, group::VERSION, 0, 1) {
            Ok(answer) => answer.first().copied().unwrap_or_default(),
            // A plain task has none.
            Err(Fault::Number { .. }) => 0,
            Err(fault) => return Err(fault),
        };
        Ok((version, self.wire.read(self.port, group::LIST_SIZES, 0, 64)?))
    }

    /// A list that has exactly this length.
    fn whole(&mut self, group: u32, length: u32) -> Result<Vec<u8>, Fault> {
        if length == 0 {
            return Ok(Vec::new());
        }
        if length > LARGEST {
            return Err(Fault::TooLarge);
        }
        let list = self.wire.read(self.port, group, 0, length)?;
        if u32::try_from(list.len()) == Ok(length) { Ok(list) } else { Err(Fault::NotUnderstood("the length of the list of names")) }
    }

    /// The bytes of these variables, in the same order. Each is given with the size it is expected to have.
    ///
    /// # Errors
    /// The first [`Fault`] with any of them.
    pub fn read(&mut self, wanted: &[(&str, usize)]) -> Result<Vec<Vec<u8>>, Fault> {
        let mut values = Vec::with_capacity(wanted.len());
        for some in wanted.chunks(AT_ONCE) {
            let sent = self.heads(some)?;
            let size: usize = some.iter().map(|(_, size)| size).sum();
            let answer = self.many(group::MANY_READ, some.len(), &sent, 4 * some.len() + size)?;
            // The number of an error for each name, then the bytes of all.
            let (errors, mut bytes) = answer.split_at_checked(4 * some.len()).ok_or(Fault::NotUnderstood("the answer to a read"))?;
            no_errors(errors, some.iter().map(|(name, _)| *name))?;
            if bytes.len() != size {
                return Err(Fault::NotUnderstood("the answer to a read"));
            }
            for (_, size) in some {
                let (own, rest) = bytes.split_at_checked(*size).ok_or(Fault::NotUnderstood("the answer to a read"))?;
                bytes = rest;
                values.push(own.to_vec());
            }
        }
        Ok(values)
    }

    /// Writes these bytes into the variables of these names. The size of each must be that of the variable.
    ///
    /// # Semantics
    /// Every size is compared with the PLC before anything is written. When it fails after that, some of the values may have been written.
    ///
    /// # Errors
    /// The first [`Fault`] with any of them.
    pub fn write(&mut self, values: &[(&str, &[u8])]) -> Result<(), Fault> {
        let sized: Vec<(&str, usize)> = values.iter().map(|(name, bytes)| (*name, bytes.len())).collect();
        let mut requests = Vec::new();
        for (some, sized) in values.chunks(AT_ONCE).zip(sized.chunks(AT_ONCE)) {
            let mut sent = self.heads(sized)?;
            sent.extend(some.iter().flat_map(|(_, bytes)| *bytes));
            requests.push((some, sent));
        }
        for (some, sent) in requests {
            let answer = self.many(group::MANY_WRITE, some.len(), &sent, 4 * some.len())?;
            no_errors(&answer, some.iter().map(|(name, _)| *name))?;
        }
        Ok(())
    }

    /// The heads of a request for the values of many names: for each the group, the handle and the size.
    fn heads(&mut self, wanted: &[(&str, usize)]) -> Result<Vec<u8>, Fault> {
        let new: BTreeSet<&str> = wanted.iter().map(|(name, _)| *name).filter(|name| !self.held.contains_key(*name)).collect();
        if !new.is_empty() {
            self.look_up(&new.into_iter().collect::<Vec<_>>())?;
        }
        let mut heads = Vec::with_capacity(12 * wanted.len());
        for (name, asked) in wanted {
            let held = self.held.get(*name).ok_or(Fault::NotUnderstood("the answer for a handle"))?;
            if held.size != *asked {
                return Err(Fault::OtherSize { name: (*name).to_owned(), asked: *asked, has: held.size });
            }
            let size = u32::try_from(*asked).map_err(|_| Fault::TooLarge)?;
            heads.extend([group::VALUE_BY_HANDLE, held.handle, size].iter().flat_map(|number| number.to_le_bytes()));
        }
        Ok(heads)
    }

    /// Fetches the handle of these names, and then the size of each. In that order a program that changes in between can do no harm: the handle
    /// is void.
    fn look_up(&mut self, names: &[&str]) -> Result<(), Fault> {
        let texts = names.iter().map(|name| text(name)).collect::<Result<Vec<_>, Fault>>()?;
        let ask = |group, reads| texts.iter().map(|text| Part { group, reads, sends: text.clone() }).collect::<Vec<_>>();
        let handles: Vec<Result<Option<u32>, u32>> =
            self.many_read_write(&ask(group::HANDLE_BY_NAME, 4))?.into_iter().map(|answer| answer.map(|bytes| number(&bytes, 0))).collect();
        // Before anything can fail, so that each is given back.
        self.handles.extend(handles.iter().filter_map(|handle| handle.ok().flatten()));
        let places = self.many_read_write(&ask(group::PLACE_BY_NAME, 12))?;
        for ((name, handle), place) in names.iter().zip(handles).zip(places) {
            let handle = handle.map_err(|error| Fault::from_number(error, Some(name)))?.ok_or(Fault::NotUnderstood("the answer for a handle"))?;
            let place = place.map_err(|error| Fault::from_number(error, Some(name)))?;
            let size = number(&place, 8).and_then(|size| usize::try_from(size).ok()).ok_or(Fault::NotUnderstood("the answer for a size"))?;
            self.held.insert((*name).to_owned(), Held { handle, size });
        }
        Ok(())
    }

    /// Sends many parts in one request and gives the bytes that came back.
    fn many(&mut self, group: u32, count: usize, sent: &[u8], answer: usize) -> Result<Vec<u8>, Fault> {
        let (Ok(count), Ok(answer)) = (u32::try_from(count), u32::try_from(answer)) else { return Err(Fault::TooLarge) };
        self.wire.read_write(self.port, group, count, answer, sent)
    }

    /// Many requests that each send and read, in one. Gives the bytes of each, or the number of its error.
    fn many_read_write(&mut self, parts: &[Part]) -> Result<Vec<Result<Vec<u8>, u32>>, Fault> {
        let (mut sent, mut expected) = (Vec::new(), 8 * parts.len());
        for part in parts {
            let length = u32::try_from(part.sends.len()).map_err(|_| Fault::TooLarge)?;
            sent.extend([part.group, 0, part.reads, length].iter().flat_map(|number| number.to_le_bytes()));
            expected += part.reads as usize;
        }
        sent.extend(parts.iter().flat_map(|part| &part.sends));
        let answer = self.many(group::MANY_READ_WRITE, parts.len(), &sent, expected)?;
        apart(&answer, parts.len()).ok_or(Fault::NotUnderstood("the answer for many names"))
    }
}

impl Drop for Connection {
    /// Gives the handles back. If that fails the PLC has gone, or was restarted, and the handles with it.
    fn drop(&mut self) {
        let handles = std::mem::take(&mut self.handles);
        for some in handles.chunks(AT_ONCE) {
            let mut sent: Vec<u8> = some.iter().flat_map(|_| [group::RELEASE_HANDLE, 0, 4]).flat_map(u32::to_le_bytes).collect();
            sent.extend(some.iter().flat_map(|handle| handle.to_le_bytes()));
            if self.many(group::MANY_WRITE, some.len(), &sent, 4 * some.len()).is_err() {
                return;
            }
        }
    }
}

/// The name as it is sent, with a zero after it. The list gives each byte of a name as one character, so it goes back the same way. A name with
/// any other character, or with a zero in it (after which a PLC reads no further), is one no PLC has.
fn text(name: &str) -> Result<Vec<u8>, Fault> {
    let bytes = name.chars().map(|character| u8::try_from(character).ok().filter(|byte| *byte != 0));
    bytes.chain([Some(0)]).collect::<Option<Vec<u8>>>().ok_or_else(|| Fault::NoSuchName(name.to_owned()))
}

/// The number for each name, which must all be zero, and as many as there are names.
fn no_errors<'a>(errors: &[u8], names: impl ExactSizeIterator<Item = &'a str>) -> Result<(), Fault> {
    let (each, rest) = errors.as_chunks::<4>();
    if each.len() != names.len() || !rest.is_empty() {
        return Err(Fault::NotUnderstood("the errors of a request"));
    }
    match each.iter().map(|error| u32::from_le_bytes(*error)).zip(names).find(|(error, _)| *error != 0) {
        Some((error, name)) => Err(Fault::from_number(error, Some(name))),
        None => Ok(()),
    }
}

/// The answers in the reply to many requests: a number and a length for each, then the bytes of all.
fn apart(answer: &[u8], count: usize) -> Option<Vec<Result<Vec<u8>, u32>>> {
    let (heads, mut bytes) = answer.split_at_checked(8 * count)?;
    let mut taken = Vec::with_capacity(count);
    for head in heads.as_chunks::<8>().0 {
        let (error, length) = (number(head, 0)?, number(head, 4)?);
        let (own, rest) = bytes.split_at_checked(usize::try_from(length).ok()?)?;
        bytes = rest;
        taken.push(if error == 0 { Ok(own.to_vec()) } else { Err(error) });
    }
    Some(taken)
}

/// The number at that byte.
fn number(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at.checked_add(4)?)?.try_into().ok().map(u32::from_le_bytes)
}

#[cfg(test)]
mod tests;
