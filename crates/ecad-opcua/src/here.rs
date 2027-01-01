//! Whether an OPC UA server answers on this computer.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use ecad_plc_link::address::OPC_UA_PORT;

/// How long it may take to answer. It is on this computer.
const PATIENCE: Duration = Duration::from_millis(500);
/// The least a message may hold, by the standard.
const BUFFER: u32 = 8192;

/// The address of the OPC UA server on the usual port of this computer, if one answers. It is only greeted: nothing is opened, read or logged in to.
pub fn here() -> Option<String> {
    let url = format!("opc.tcp://localhost:{OPC_UA_PORT}");
    greets(OPC_UA_PORT, &url).then_some(url)
}

/// Whether what listens on `port` of this computer answers the greeting of OPC UA as a server does.
pub fn greets(port: u16, url: &str) -> bool {
    let greet = || -> std::io::Result<bool> {
        let mut stream = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), PATIENCE)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        stream.write_all(&hello(url))?;
        let mut begins = [0; 4];
        stream.read_exact(&mut begins)?;
        Ok(matches!(&begins, b"ACKF" | b"ERRF"))
    };
    greet().unwrap_or(false)
}

/// The first message of a client: version 0, the buffers, no limit on messages, and the address.
fn hello(url: &str) -> Vec<u8> {
    let text = url.as_bytes();
    let length = |n: usize| u32::try_from(n).unwrap_or_default().to_le_bytes();
    let numbers = [0, BUFFER, BUFFER, 0, 0].into_iter().flat_map(u32::to_le_bytes);
    let body: Vec<u8> = numbers.chain(length(text.len())).chain(text.iter().copied()).collect();
    [b"HELF".as_slice(), &length(body.len().saturating_add(8)), &body].concat()
}
