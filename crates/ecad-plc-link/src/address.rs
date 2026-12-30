//! Where a PLC is, and a person's yes to work with it.
//!
//! # Semantics
//! - An [`Address`] says where a PLC is and gives no right to anything.
//! - An [`Approved`] address is made in one way only, [`Approved::by_person`], which takes the address as the person confirmed it. It can't be
//!   changed, read from a file or made from an address alone, and a connection that can write is made to nothing else.

use std::fmt;
use std::str::FromStr;

/// Where a PLC is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Address {
    /// A TwinCAT PLC.
    Ads(AdsAddress),
}

/// The address of a program in TwinCAT, written `10.0.0.1.1.1:851`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AdsAddress {
    /// The AMS NetId of the PLC.
    pub net_id: [u8; 6],
    /// The port of the program in it.
    pub port: u16,
}

/// Text that is no address of a PLC.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("“{0}” is not the address of a TwinCAT PLC: write its AMS NetId and its port, such as 10.0.0.1.1.1:851")]
pub struct NotAnAddress(pub String);

impl FromStr for Address {
    type Err = NotAnAddress;

    fn from_str(text: &str) -> Result<Address, NotAnAddress> {
        ads(text.trim()).map(Address::Ads).ok_or_else(|| NotAnAddress(text.to_owned()))
    }
}

fn ads(text: &str) -> Option<AdsAddress> {
    let (net_id, port) = text.split_once(':')?;
    let parts = net_id.split('.').map(|part| part.parse().ok()).collect::<Option<Vec<u8>>>()?;
    Some(AdsAddress { net_id: parts.try_into().ok()?, port: port.parse().ok()? })
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Address::Ads(AdsAddress { net_id: [a, b, c, d, e, g], port }) => write!(f, "{a}.{b}.{c}.{d}.{e}.{g}:{port}"),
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
        self.0
    }
}
