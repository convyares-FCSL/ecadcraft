//! Network connections: each place a device joins a network, a PLC slot as much as a drive or a valve block.
//!
//! # Semantics
//! - A device has none, one or several ([`crate::Device::network_connections`]), in order. What kind of device it is says
//!   nothing about it: a connection is stated, never worked out.
//! - Two connections are on one network when their type and their network's name are the same (the name without case). One
//!   that says neither is on no network ([`NetworkConnection::place`]).
//! - Everything is strict on read: an unknown word or field, or invalid text, is a read error.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::naming::text::Text;
use crate::{CableId, DeviceId};

/// The highest number a network address has.
pub const MAX_ADDRESS_NUMBER: u16 = 65_535;
/// The most network connections one device has.
pub const MAX_CONNECTIONS: usize = 32;
/// The most ports one network connection has.
pub const MAX_PORTS: usize = 64;

/// The name of a network (`Line 1`), or a port's as printed on the device (`X1 P1`).
pub type NetworkText = Text<32>;

crate::word_enum! {
    /// What a network is.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum NetworkType {
        Profinet,
        Ethercat,
        EthernetIp,
        ModbusTcp,
        /// Ethernet with no fieldbus on it, or none that is said.
        Ethernet,
        Profibus,
        IoLink,
        ModbusRtu,
        Canopen,
        Devicenet,
        CcLink,
        Powerlink,
        AsInterface,
        Rs232,
        Rs422,
        Rs485,
        /// Any other: the network's name says what it is.
        Custom,
    }
}

crate::word_enum! {
    /// How a device is connected to a network: the connector at its ports, or its terminals.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum ConnectedBy {
        Rj45,
        M12,
        Fibre,
        Terminals,
        Dsub,
    }
}

impl ConnectedBy {
    /// As a person reads it.
    pub fn label(self) -> &'static str {
        match self {
            ConnectedBy::Rj45 => "RJ45",
            ConnectedBy::M12 => "M12",
            ConnectedBy::Fibre => "Fibre",
            ConnectedBy::Terminals => "Terminals",
            ConnectedBy::Dsub => "D-sub",
        }
    }
}

/// What the addresses on a type of network are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressForm {
    /// An IPv4 address of one device.
    Ip,
    /// A whole number from the first to the last.
    Number(u16, u16),
    /// Nothing is said of them.
    Any,
}

impl NetworkType {
    /// As a person reads it.
    pub fn label(self) -> &'static str {
        match self {
            NetworkType::Profinet => "PROFINET",
            NetworkType::Ethercat => "EtherCAT",
            NetworkType::EthernetIp => "EtherNet/IP",
            NetworkType::ModbusTcp => "Modbus TCP",
            NetworkType::Ethernet => "Ethernet",
            NetworkType::Profibus => "PROFIBUS",
            NetworkType::IoLink => "IO-Link",
            NetworkType::ModbusRtu => "Modbus RTU",
            NetworkType::Canopen => "CANopen",
            NetworkType::Devicenet => "DeviceNet",
            NetworkType::CcLink => "CC-Link",
            NetworkType::Powerlink => "POWERLINK",
            NetworkType::AsInterface => "AS-Interface",
            NetworkType::Rs232 => "RS-232",
            NetworkType::Rs422 => "RS-422",
            NetworkType::Rs485 => "RS-485",
            NetworkType::Custom => "Custom",
        }
    }

    /// What its addresses are.
    pub fn address_form(self) -> AddressForm {
        match self {
            NetworkType::Profinet | NetworkType::EthernetIp | NetworkType::ModbusTcp | NetworkType::Ethernet => AddressForm::Ip,
            NetworkType::Ethercat => AddressForm::Number(1, MAX_ADDRESS_NUMBER),
            NetworkType::Profibus => AddressForm::Number(0, 125),
            NetworkType::ModbusRtu => AddressForm::Number(1, 247),
            NetworkType::Canopen => AddressForm::Number(1, 127),
            NetworkType::Devicenet => AddressForm::Number(0, 63),
            NetworkType::CcLink => AddressForm::Number(1, 64),
            NetworkType::Powerlink => AddressForm::Number(1, 240),
            NetworkType::AsInterface => AddressForm::Number(1, 31),
            // What is sent over a serial line says what its addresses are, not the line.
            NetworkType::IoLink | NetworkType::Rs232 | NetworkType::Rs422 | NetworkType::Rs485 | NetworkType::Custom => AddressForm::Any,
        }
    }
}

impl AddressForm {
    /// Whether `address` can be a device's on such a network.
    pub fn takes(self, address: NetAddress) -> bool {
        match (self, address) {
            (AddressForm::Any, _) => true,
            (AddressForm::Ip, NetAddress::Ip(a)) => {
                !(a.octets()[0] == 0 || a.is_loopback() || a.is_multicast() || a.is_broadcast() || a.octets()[0] >= 240)
            }
            (AddressForm::Number(first, last), NetAddress::Number(n)) => (first..=last).contains(&n),
            (AddressForm::Ip, NetAddress::Number(_)) | (AddressForm::Number(..), NetAddress::Ip(_)) => false,
        }
    }
}

/// An address on a network: an IPv4 address or a number.
///
/// # Semantics
/// Written as text: four dotted numbers are an IP address (`192.168.0.10`), a whole number is just that (`3`). Anything
/// else is refused on input and a read error in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NetAddress {
    /// An IPv4 address (`core::net`: plain data, no system access).
    Ip(core::net::Ipv4Addr),
    Number(u16),
}

impl NetAddress {
    /// The address `text` names, if it is one.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::network::NetAddress;
    /// assert_eq!(NetAddress::parse("3"), Some(NetAddress::Number(3)));
    /// assert!(matches!(NetAddress::parse("192.168.0.10"), Some(NetAddress::Ip(_))));
    /// assert_eq!(NetAddress::parse("3a"), None);
    /// ```
    pub fn parse(text: &str) -> Option<NetAddress> {
        let t = text.trim();
        if t.contains('.') {
            return t.parse::<core::net::Ipv4Addr>().ok().map(NetAddress::Ip);
        }
        crate::naming::words::uint(t, u32::from(MAX_ADDRESS_NUMBER))
            .filter(|_| t.len() <= 5)
            .and_then(|n| u16::try_from(n).ok())
            .map(NetAddress::Number)
    }
}

impl fmt::Display for NetAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetAddress::Ip(a) => write!(f, "{a}"),
            NetAddress::Number(n) => write!(f, "{n}"),
        }
    }
}

impl Serialize for NetAddress {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for NetAddress {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        // A file has it in its one written form.
        NetAddress::parse(&text)
            .filter(|a| a.to_string() == text)
            .ok_or_else(|| serde::de::Error::custom(format!("`{}` is not a network address (an IP address or a whole number)", text.escape_debug())))
    }
}

/// One place a device joins a network. Each part is left out until somebody says it.
///
/// # Example
/// ```
/// use ecad_model::objects::network::{NetAddress, NetworkConnection, NetworkType};
/// let c = NetworkConnection { network: Some(NetworkType::Profibus), address: NetAddress::parse("4"), ..Default::default() };
/// assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"network":"profibus","address":"4"}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkConnection {
    /// What the network is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkType>,
    /// Which one it is, where the project has several, or what a custom one is (`Line 1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<NetworkText>,
    /// The device's address there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<NetAddress>,
    /// Its ports there, by the names printed on the device.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<NetworkText>,
    /// How it is connected there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected_by: Option<ConnectedBy>,
}

/// A port of a device's network connections, as the end of a cable names it.
///
/// # Semantics
/// The port is named, not counted, so the order of a device's ports and connections says nothing. A port the device has no
/// more is kept, as a deleted device is: the cable is still there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CablePort {
    pub device: DeviceId,
    pub port: NetworkText,
}

impl CablePort {
    /// What tells the port from the device's others ([`port_key`]).
    pub fn key(&self) -> String {
        port_key(&self.port)
    }
}

/// A port's name without case: two ports of one device with one key are one port.
pub fn port_key(port: &NetworkText) -> String {
    port.as_str().to_lowercase()
}

/// A network and an address on it: what two connections share when they clash. Ordered by network, then address.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NetworkPlace {
    pub network: Option<NetworkType>,
    /// The network's name in lower case; empty when it has none.
    pub name: String,
    pub address: Option<NetAddress>,
}

impl NetworkConnection {
    /// The network as people say it: its type, then its name (`PROFINET Line 1`); empty when neither is said.
    pub fn network_words(&self) -> String {
        let name = self.name.as_ref().map(|n| n.as_str());
        match (self.network, name) {
            // A custom network is what its name says.
            (Some(NetworkType::Custom) | None, Some(n)) => n.to_string(),
            (Some(t), n) => std::iter::once(t.label()).chain(n).collect::<Vec<_>>().join(" "),
            (None, None) => String::new(),
        }
    }

    /// Its network and its address there.
    pub fn place(&self) -> NetworkPlace {
        let name = self.name.as_ref().map(|n| n.as_str().to_lowercase()).unwrap_or_default();
        NetworkPlace { network: self.network, name, address: self.address }
    }
}

impl NetworkPlace {
    /// Whether it says both a network and an address there, so that another connection can clash with it.
    pub fn is_addressed(&self) -> bool {
        self.address.is_some() && (self.network.is_some() || !self.name.is_empty())
    }
}

/// The connections in words, as a merge shows them.
pub(crate) fn connections_shown<L: AsRef<[NetworkConnection]>>(list: &L, _: &[&crate::Document]) -> String {
    let one = |c: &NetworkConnection| {
        let ports: Vec<&str> = c.ports.iter().map(|p| p.as_str()).collect();
        let parts = [
            c.network_words(),
            c.address.map(|a| a.to_string()).unwrap_or_default(),
            ports.join(", "),
            c.connected_by.map(|b| b.label().to_string()).unwrap_or_default(),
        ];
        parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
    };
    let list = list.as_ref();
    if list.is_empty() { "(none)".into() } else { list.iter().map(one).collect::<Vec<_>>().join("; ") }
}

impl crate::Document {
    /// Every network connection of the project, by network and then address, and last those with no network said yet: the
    /// device and its place in the device's list.
    /// Read from the index, never a walk of the devices.
    pub fn network_connections(&self) -> impl Iterator<Item = (DeviceId, usize)> + '_ {
        let said = |blank: bool| self.index.network_places.iter().filter(move |(p, _)| (p.network.is_none() && p.name.is_empty()) == blank);
        said(false).chain(said(true)).flat_map(|(_, at)| at.keys().copied())
    }

    /// The cables with an end at port `key` ([`port_key`]) of device `d`, one that has both its ends there twice.
    pub fn cables_at_port(&self, d: DeviceId, key: &str) -> Vec<CableId> {
        let at = self.index.port_cables.get(&(d, key.to_string()));
        at.into_iter().flatten().flat_map(|(k, n)| std::iter::repeat_n(*k, *n as usize)).collect()
    }

    /// The cables with an end at any port of device `d`, one the device has no more included, each once.
    pub fn cables_at_ports_of(&self, d: DeviceId) -> std::collections::BTreeSet<CableId> {
        self.index.port_cables.range((d, String::new())..).take_while(|((of, _), _)| *of == d).flat_map(|(_, at)| at.keys().copied()).collect()
    }

    /// Every cable with an end at a network port, each once, in ID order.
    pub fn cables_at_ports(&self) -> std::collections::BTreeSet<CableId> {
        self.index.port_cables.values().flat_map(|at| at.keys().copied()).collect()
    }

    /// The connections at `place`, in device order.
    pub fn connections_at(&self, place: &NetworkPlace) -> impl Iterator<Item = (DeviceId, usize)> + '_ {
        crate::document::index::referrers(&self.index.network_places, place)
    }
}
