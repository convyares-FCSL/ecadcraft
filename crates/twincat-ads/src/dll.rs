//! Beckhoff's `TcAdsDll.dll`: all the `unsafe` code there is.
//!
//! # Semantics
//! - Seven functions are looked up in the file: open and close a port, its time limit, the address of this computer, the state, a read, and a
//!   write with an answer. The one that starts and stops a PLC (`AdsSyncWriteControlReqEx`) is not among them.
//! - The file is loaded from a full path, and what it needs in turn only from its own folder and the system folder of Windows.
//! - It stays loaded as long as a [`Port`] or a [`Dll`] is left, and its functions can be called through those alone.
//! - What is given to this module and what comes back is safe: slices go in, bytes come out, and a count from the library is checked against
//!   the buffer it is about.
//!
//! The declarations follow Beckhoff's public documentation, TwinCAT 3 ADS-DLL C++, whose page is named beside each:
//! `https://infosys.beckhoff.com/content/1033/tc3_adsdll2/<page>.html`. `LONG` and `ULONG` are 32 bits on Windows, `USHORT` 16.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::Path;
use std::sync::Arc;

use libloading::os::windows::{LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library};

use crate::connection::{Fault, LARGEST, Wire};

/// `AmsAddr`, page 117550731, with the `AmsNetId` of page 117551755 in it: six bytes and a 16-bit number, with no gap between them.
#[repr(C)]
struct AmsAddr {
    net_id: [u8; 6],
    port: u16,
}

const _: () = assert!(size_of::<AmsAddr>() == 8);

/// `AdsPortOpenEx`, page 117535499. Gives the port, or 0.
type PortOpen = unsafe extern "system" fn() -> i32;
/// `AdsPortCloseEx`, page 117536523: the port.
type PortClose = unsafe extern "system" fn(i32) -> i32;
/// `AdsGetLocalAddressEx`, page 117537547: the port, where to put the address.
type LocalAddress = unsafe extern "system" fn(i32, *mut AmsAddr) -> i32;
/// `AdsSyncSetTimeoutEx`, page 117546763: the port, the milliseconds.
type SetTimeout = unsafe extern "system" fn(i32, i32) -> i32;
/// `AdsSyncReadStateReqEx`, page 117543691: the port, the address, the state of ADS, the state of the device.
type ReadState = unsafe extern "system" fn(i32, *mut AmsAddr, *mut u16, *mut u16) -> i32;
/// `AdsSyncReadReqEx2`, page 117539595: the port, the address, the group, the offset, the length, the buffer, how much came.
type Read = unsafe extern "system" fn(i32, *mut AmsAddr, u32, u32, u32, *mut c_void, *mut u32) -> i32;
/// `AdsSyncReadWriteReqEx2`, page 117540619: the port, the address, the group, the offset, the length and buffer to read into, the length and
/// buffer to write from, how much came.
type ReadWrite = unsafe extern "system" fn(i32, *mut AmsAddr, u32, u32, u32, *mut c_void, u32, *mut c_void, *mut u32) -> i32;

/// The library with the functions that are used. They can be called as long as it is loaded, so they stay private, beside it.
pub(crate) struct Dll {
    open: PortOpen,
    close: PortClose,
    local_address: LocalAddress,
    set_timeout: SetTimeout,
    read_state: ReadState,
    read: Read,
    read_write: ReadWrite,
    _library: Library,
}

impl Dll {
    /// Loads it from this full path. `None`: it is not there, or is not the file it should be.
    pub(crate) fn load(path: &Path) -> Option<Arc<Dll>> {
        if !path.is_absolute() {
            return None;
        }
        // SAFETY: loading a library runs its start-up code. This one is made to be loaded by any program. The caller takes the
        // folder from TwinCAT's entry in the registry, which only an administrator can change. The path is a full one, so it is looked for
        // nowhere else.
        let library = unsafe { Library::load_with_flags(path, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        // SAFETY: each type is what the documentation gives for the function of that name. The copies are kept beside the library in `Dll`,
        // which is private to this module but for its name, so none is called after the library is gone.
        unsafe {
            Some(Arc::new(Dll {
                open: *library.get::<PortOpen>(b"AdsPortOpenEx\0").ok()?,
                close: *library.get::<PortClose>(b"AdsPortCloseEx\0").ok()?,
                local_address: *library.get::<LocalAddress>(b"AdsGetLocalAddressEx\0").ok()?,
                set_timeout: *library.get::<SetTimeout>(b"AdsSyncSetTimeoutEx\0").ok()?,
                read_state: *library.get::<ReadState>(b"AdsSyncReadStateReqEx\0").ok()?,
                read: *library.get::<Read>(b"AdsSyncReadReqEx2\0").ok()?,
                read_write: *library.get::<ReadWrite>(b"AdsSyncReadWriteReqEx2\0").ok()?,
                _library: library,
            }))
        }
    }
}

/// Opens a port to talk to that computer, whose requests each end within so many milliseconds.
pub(crate) fn open(dll: &Arc<Dll>, net_id: [u8; 6], limit_ms: i32) -> Result<Box<dyn Wire>, Fault> {
    Ok(Box::new(Port::open(dll, net_id, limit_ms)?))
}

/// The AMS NetId of this computer, which its router tells. No PLC is asked.
pub(crate) fn local_net_id(dll: &Arc<Dll>, limit_ms: i32) -> Result<[u8; 6], Fault> {
    let port = Port::open(dll, [0; 6], limit_ms)?;
    let mut own = port.address(0);
    // SAFETY: the port is open, and the pointer is to a variable of this function of the type the call takes. The call is done when it
    // returns.
    checked(unsafe { (port.dll.local_address)(port.number, &mut own) })?;
    if own.net_id == [0; 6] { Err(Fault::NotUnderstood("the NetId of this computer")) } else { Ok(own.net_id) }
}

/// A port of our own at the router of TwinCAT. It is neither copied nor given away, so it is closed once, when it is dropped.
struct Port {
    dll: Arc<Dll>,
    number: i32,
    net_id: [u8; 6],
}

impl Port {
    fn open(dll: &Arc<Dll>, net_id: [u8; 6], limit_ms: i32) -> Result<Port, Fault> {
        // SAFETY: it takes nothing, and gives a number.
        let number = unsafe { (dll.open)() };
        if number == 0 {
            return Err(Fault::NoRouter);
        }
        // From here on, dropping the port closes it.
        let port = Port { dll: Arc::clone(dll), number, net_id };
        // SAFETY: two plain numbers, and the port is open.
        checked(unsafe { (port.dll.set_timeout)(port.number, limit_ms) })?;
        Ok(port)
    }

    fn address(&self, port: u16) -> AmsAddr {
        AmsAddr { net_id: self.net_id, port }
    }
}

impl Wire for Port {
    fn state(&mut self, port: u16) -> Result<u16, Fault> {
        let mut room = Room::new(self.address(port), 0, &[])?;
        // SAFETY: the port is open, and the three pointers are into `room`, each of the type the call takes. `finished` keeps the room
        // for good when the call gave up waiting.
        let error = unsafe { (self.dll.read_state)(self.number, &raw mut room.to, &raw mut room.state, &raw mut room.device) };
        Ok(finished(room, error)?.state)
    }

    fn read(&mut self, port: u16, group: u32, offset: u32, length: u32) -> Result<Vec<u8>, Fault> {
        let mut room = Room::new(self.address(port), length, &[])?;
        let answer = room.answer.as_mut_ptr().cast();
        // SAFETY: the port is open. `answer` has exactly `length` bytes, which is what the call is told, and the other pointers are into
        // `room`. `finished` keeps the room for good when the call gave up waiting.
        let error = unsafe { (self.dll.read)(self.number, &raw mut room.to, group, offset, length, answer, &raw mut room.came) };
        finished(room, error)?.received()
    }

    fn read_write(&mut self, port: u16, group: u32, offset: u32, length: u32, sent: &[u8]) -> Result<Vec<u8>, Fault> {
        let sent_length = u32::try_from(sent.len()).map_err(|_| Fault::TooLarge)?;
        let mut room = Room::new(self.address(port), length, sent)?;
        let answer = room.answer.as_mut_ptr().cast();
        let sent = room.sent.as_mut_ptr().cast();
        // SAFETY: the port is open. `answer` has exactly `length` bytes and `sent` exactly `sent_length`, which is what the call is told of
        // each, and they do not overlap. The documentation gives `sent` as a pointer that may be written to, and it is a copy of our own.
        // The other pointers are into `room`. `finished` keeps the room for good when the call gave up waiting.
        let error =
            unsafe { (self.dll.read_write)(self.number, &raw mut room.to, group, offset, length, answer, sent_length, sent, &raw mut room.came) };
        finished(room, error)?.received()
    }
}

/// All the memory one request is told of.
struct Room {
    to: AmsAddr,
    answer: Vec<u8>,
    sent: Vec<u8>,
    came: u32,
    state: u16,
    device: u16,
}

impl Room {
    /// Room for an answer of exactly this length, with a copy of what is sent.
    fn new(to: AmsAddr, length: u32, sent: &[u8]) -> Result<Box<Room>, Fault> {
        let mut answer = buffer(length as usize)?;
        answer.resize(length as usize, 0);
        let mut copy = buffer(sent.len())?;
        copy.extend_from_slice(sent);
        Ok(Box::new(Room { to, answer, sent: copy, came: 0, state: 0, device: 0 }))
    }

    /// The part of the answer that was filled. A count past its end is a broken answer.
    fn received(mut self) -> Result<Vec<u8>, Fault> {
        let came = usize::try_from(self.came).ok().filter(|came| *came <= self.answer.len());
        let came = came.ok_or(Fault::NotUnderstood("the length of an answer"))?;
        self.answer.truncate(came);
        Ok(self.answer)
    }
}

/// Gives the room back once the library is done with it. The documentation does not say whether an answer that comes after the time limit
/// is still written, so the memory of such a request is never used again: a little is lost at each time-out, and a connection ends with one.
fn finished(room: Box<Room>, error: i32) -> Result<Box<Room>, Fault> {
    match checked(error) {
        Ok(()) => Ok(room),
        Err(Fault::TimedOut) => {
            Box::leak(room);
            Err(Fault::TimedOut)
        }
        Err(other) => Err(other),
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        // SAFETY: the port was opened by the counterpart of this call, and is closed here only. Nothing can be done about a failure.
        unsafe { (self.dll.close)(self.number) };
    }
}

fn checked(error: i32) -> Result<(), Fault> {
    if error == 0 { Ok(()) } else { Err(Fault::from_number(error.cast_unsigned(), None)) }
}

/// An empty buffer with room for exactly so many bytes.
fn buffer(size: usize) -> Result<Vec<u8>, Fault> {
    if size > LARGEST as usize {
        return Err(Fault::TooLarge);
    }
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(size).map_err(|_| Fault::TooLarge)?;
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(length: u32, came: u32) -> Box<Room> {
        let mut room = Room::new(AmsAddr { net_id: [0; 6], port: 0 }, length, b"ab").unwrap();
        room.came = came;
        room
    }

    #[test]
    fn a_count_past_the_buffer_is_refused_and_a_buffer_has_a_limit() {
        assert_eq!((room(4, 0).answer.len(), room(4, 0).sent.as_slice()), (4, b"ab".as_slice()));
        assert_eq!(room(4, 4).received().unwrap().len(), 4);
        assert_eq!(room(4, 1).received().unwrap().len(), 1);
        assert_eq!(room(4, 5).received(), Err(Fault::NotUnderstood("the length of an answer")));
        assert_eq!(Room::new(AmsAddr { net_id: [0; 6], port: 0 }, LARGEST + 1, &[]).err(), Some(Fault::TooLarge));
    }

    #[test]
    fn a_request_that_ran_out_of_time_gives_no_answer() {
        assert!(finished(room(4, 4), 0).is_ok());
        assert_eq!(finished(room(4, 4), 0x745).err(), Some(Fault::TimedOut));
        assert!(finished(room(4, 4), 0x710).is_err());
    }

    #[test]
    fn a_file_that_is_not_the_library_is_none() {
        assert!(Dll::load(Path::new("TcAdsDll.dll")).is_none(), "a bare name");
        assert!(Dll::load(&std::env::current_exe().unwrap().with_file_name("no-such-file.dll")).is_none(), "no file");
        // A library of Windows that is there, and has none of the functions.
        assert!(Dll::load(Path::new(r"C:\Windows\System32\version.dll")).is_none(), "another library");
    }
}
