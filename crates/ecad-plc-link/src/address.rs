//! Where a PLC is, and a person's yes to work with it.
//!
//! # Semantics
//! - An [`Address`] says where a PLC is and gives no right to anything.
//! - An [`Approved`] address is made in one way only, [`Approved::by_person`], which takes the address as the person confirmed it. It can't be
//!   changed, read from a file or made from an address alone, and a connection that can write is made to nothing else.

use std::fmt;
use std::str::FromStr;

/// Where a PLC is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Address {
    /// A TwinCAT PLC.
    Ads(AdsAddress),
    /// The OPC UA server of a PLC.
    OpcUa(OpcUaAddress),
}

/// The address of a program in TwinCAT, written `10.0.0.1.1.1:851`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AdsAddress {
    /// The AMS NetId of the PLC.
    pub net_id: [u8; 6],
    /// The port of the program in it.
    pub port: u16,
}

/// The address of an OPC UA server, written `opc.tcp://10.0.0.1:4840`, with a path after it where the server has one.
///
/// # Semantics
/// It has a computer and no name or password, which an address would be stored and shown with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OpcUaAddress(String);

/// What the address of an OPC UA server begins with.
const OPC_UA: &str = "opc.tcp://";

impl OpcUaAddress {
    /// The address in full.
    pub fn url(&self) -> &str {
        &self.0
    }
}

/// Text that is no address of a PLC.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "“{0}” is not the address of a PLC: write the AMS NetId and the port of a TwinCAT, such as 10.0.0.1.1.1:851, or that of an OPC UA server, such as opc.tcp://10.0.0.1:4840"
)]
pub struct NotAnAddress(pub String);

impl FromStr for Address {
    type Err = NotAnAddress;

    fn from_str(text: &str) -> Result<Address, NotAnAddress> {
        let of = text.trim();
        ads(of).map(Address::Ads).or_else(|| opc_ua(of).map(Address::OpcUa)).ok_or_else(|| NotAnAddress(text.to_owned()))
    }
}

fn ads(text: &str) -> Option<AdsAddress> {
    let (net_id, port) = text.split_once(':')?;
    let parts = net_id.split('.').map(|part| part.parse().ok()).collect::<Option<Vec<u8>>>()?;
    Some(AdsAddress { net_id: parts.try_into().ok()?, port: port.parse().ok()? })
}

fn opc_ua(text: &str) -> Option<OpcUaAddress> {
    let (begins, rest) = text.split_at_checked(OPC_UA.len())?;
    let of_server = rest.split('/').next()?;
    // An IPv6 address has colons of its own, within brackets.
    let (host, port) = match of_server.strip_prefix('[') {
        Some(rest) => {
            let (host, port) = rest.split_once(']')?;
            (host, if port.is_empty() { None } else { Some(port.strip_prefix(':')?) })
        }
        None => of_server.split_once(':').map_or((of_server, None), |(host, port)| (host, Some(port))),
    };
    let is_whole = !host.is_empty() && port.is_none_or(|port| port.parse::<u16>().is_ok_and(|port| port != 0));
    let is_plain = !text.contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '@' | '?' | '#'));
    (begins.eq_ignore_ascii_case(OPC_UA) && is_whole && is_plain)
        .then(|| OpcUaAddress(format!("{OPC_UA}{}{}", of_server.to_ascii_lowercase(), rest.get(of_server.len()..).unwrap_or_default())))
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Address::Ads(AdsAddress { net_id: [a, b, c, d, e, g], port }) => write!(f, "{a}.{b}.{c}.{d}.{e}.{g}:{port}"),
            Address::OpcUa(address) => f.write_str(address.url()),
        }
    }
}

/// An address a person has approved for reading and writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved(Address);

/// What the person confirmed is not the address that was asked about.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{address} is not approved: “{confirmed}” was confirmed, and it must be the same address")]
pub struct NotApproved {
    /// The address asked about.
    pub address: Address,
    /// What was confirmed.
    pub confirmed: String,
}

impl Approved {
    /// The person's yes to this one address.
    ///
    /// # Semantics
    /// `confirmed` is the address as the person was shown it, or typed it, when they said yes. Asking for it in words keeps a yes to one PLC
    /// from being used for another.
    ///
    /// # Errors
    /// [`NotApproved`] when `confirmed` is not that address.
    pub fn by_person(address: Address, confirmed: &str) -> Result<Approved, NotApproved> {
        match confirmed.parse::<Address>() {
            Ok(said) if said == address => Ok(Approved(address)),
            Ok(_) | Err(NotAnAddress(_)) => Err(NotApproved { address, confirmed: confirmed.to_owned() }),
        }
    }

    /// The address that was approved.
    pub fn address(&self) -> Address {
        self.0.clone()
    }
}
