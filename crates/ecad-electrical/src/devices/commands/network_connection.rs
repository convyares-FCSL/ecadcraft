//! `networkconnection`: add, change or remove a network connection of a device.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::network::{
    AddressForm, ConnectedBy, MAX_ADDRESS_NUMBER, MAX_CONNECTIONS, MAX_PORTS, NetAddress, NetworkConnection, NetworkText, NetworkType, port_key,
};
use ecad_model::{CableId, Device, DeviceId, Document, Op, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Said, TextOrNumber, Words, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

impl Words for NetworkType {
    const WORDS: &'static [&'static str] = <NetworkType as Word>::WORDS;

    /// Its word (`ethernet_ip`), or its name as people write it (`EtherNet/IP`).
    fn read(text: &str) -> Option<NetworkType> {
        let t = text.trim();
        <NetworkType as Word>::parse(t).or_else(|| NetworkType::ALL.iter().copied().find(|n| n.label().eq_ignore_ascii_case(t)))
    }
}

impl Words for ConnectedBy {
    const WORDS: &'static [&'static str] = <ConnectedBy as Word>::WORDS;

    /// Its word (`dsub`), or its name as people write it (`D-sub`).
    fn read(text: &str) -> Option<ConnectedBy> {
        let t = text.trim();
        <ConnectedBy as Word>::parse(t).or_else(|| ConnectedBy::ALL.iter().copied().find(|b| b.label().eq_ignore_ascii_case(t)))
    }
}

/// Adds a network connection to a device, a PLC slot included, or changes or removes one it has. A PLC node has none: it is
/// its CPU's or its coupler's. What is left out stays as it is, and null clears it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct NetworkconnectionParams {
    /// The device, by tag or ID (`-T01`).
    pub device: String,
    /// Which of its connections, counted from 1; left out, a new one is added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<u32>,
    /// What the network is.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub network: Option<Option<Said<NetworkType>>>,
    /// Which network it is, where the project has several of that type, or what a custom one is (`Line 1`).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub name: Option<Option<String>>,
    /// The device's address there: an IP address (`192.168.0.10`) or a number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub address: Option<Option<TextOrNumber>>,
    /// Its ports there, by the names printed on the device (`["X1 P1", "X1 P2"]`).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub ports: Option<Option<Vec<String>>>,
    /// How the device is connected there.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub connected_by: Option<Option<Said<ConnectedBy>>>,
    /// Remove the connection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<bool>,
}

/// A network connection as it is now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ConnectionRow {
    /// The network's type as its word (`profinet`), or null.
    pub network: Option<String>,
    pub name: Option<String>,
    pub address: Option<String>,
    pub ports: Vec<String>,
    /// How it is connected, as its word (`rj45`), or null.
    pub connected_by: Option<String>,
}

impl From<&NetworkConnection> for ConnectionRow {
    fn from(x: &NetworkConnection) -> ConnectionRow {
        ConnectionRow {
            network: x.network.map(|n| Word::word(n).to_string()),
            name: x.name.as_ref().map(ToString::to_string),
            address: x.address.map(|a| a.to_string()),
            ports: x.ports.iter().map(ToString::to_string).collect(),
            connected_by: x.connected_by.map(|b| Word::word(b).to_string()),
        }
    }
}

/// What `networkconnection` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct NetworkconnectionReply {
    /// Whether anything changed.
    pub changed: bool,
    /// Every network connection of the device now, in order.
    pub connections: Vec<ConnectionRow>,
}
impl Reply for NetworkconnectionReply {}

/// `networkconnection`: a device's network connections.
pub enum Networkconnection {}
impl Request for Networkconnection {
    const ID: &'static str = "networkconnection";
    type Params = NetworkconnectionParams;
    type Reply = NetworkconnectionReply;
}

/// Text `t` of a network's or a port's name; none when it is blank.
fn text(t: &str, what: &str) -> Result<Option<NetworkText>, CmdError> {
    let t = t.trim();
    if t.is_empty() {
        return Ok(None);
    }
    NetworkText::new(t).map(Some).map_err(|e| CmdError::refused(format!("The {what} does not read: {e}.")))
}

/// The address `t` is; none when it is blank.
fn address(t: &str) -> Result<Option<NetAddress>, CmdError> {
    let t = t.trim();
    if t.is_empty() {
        return Ok(None);
    }
    NetAddress::parse(t).map(Some).ok_or_else(|| {
        let shown = ecad_model::naming::text::clip(t, 32);
        CmdError::refused(format!("{shown} is not a network address: an IP address (192.168.0.10) or a number from 0 to {MAX_ADDRESS_NUMBER}."))
    })
}

impl Generic for Networkconnection {
    const TITLE: &'static str = "Network Connection";

    fn run(p: NetworkconnectionParams, cx: &mut Cx<'_>) -> Result<Outcome<NetworkconnectionReply>, CmdError> {
        let c = crate::devices::tags::device_named(cx.doc, &p.device)?;
        let who = crate::devices::tags::tag_words(cx.doc, c);
        let before = cx.doc.devices().get(&c).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
        if before.device_type.is_collection() {
            return Err(CmdError::refused(format!("{who} is a PLC node: its network connections are its slots', the CPU's or the coupler's first.")));
        }
        let mut list = before.network_connections.clone();
        let at = match p.connection {
            None if p.remove == Some(true) => return Err(CmdError::refused("Say which connection to remove, counted from 1.")),
            None if list.len() >= MAX_CONNECTIONS => {
                return Err(CmdError::refused(format!("{who} has {MAX_CONNECTIONS} network connections, the most a device has.")));
            }
            None => {
                list.push(NetworkConnection::default());
                list.len() - 1
            }
            Some(n) => usize::try_from(n)
                .ok()
                .and_then(|n| n.checked_sub(1))
                .filter(|n| *n < list.len())
                .ok_or_else(|| CmdError::refused(format!("{who} has no network connection {n}: it has {}.", list.len())))?,
        };
        let label = if p.remove == Some(true) {
            list.remove(at);
            format!("Remove a network connection of {who}")
        } else if let Some(x) = list.get_mut(at) {
            if let Some(n) = p.network {
                x.network = n.map(|n| n.0);
            }
            if let Some(n) = p.name {
                x.name = text(&n.unwrap_or_default(), "network's name")?;
            }
            if let Some(a) = p.address {
                x.address = address(&a.map(|a| a.text()).unwrap_or_default())?;
            }
            if let Some(ports) = p.ports {
                let ports = ports.unwrap_or_default();
                if ports.len() > MAX_PORTS {
                    return Err(CmdError::refused(format!("A network connection has at most {MAX_PORTS} ports.")));
                }
                x.ports = ports.iter().filter_map(|t| text(t, "port's name").transpose()).collect::<Result<_, _>>()?;
            }
            if let Some(b) = p.connected_by {
                x.connected_by = b.map(|b| b.0);
            }
            match p.connection {
                None => format!("Add a network connection to {who}"),
                Some(_) => format!("Change a network connection of {who}"),
            }
        } else {
            return Err(CmdError::NotFound(ecad_model::Noun::Object));
        };
        let reply =
            NetworkconnectionReply { changed: list != before.network_connections, connections: list.iter().map(ConnectionRow::from).collect() };
        let ops: Vec<Op> = if reply.changed {
            let mut ops = cables_follow(cx.doc, c, &before.network_connections, &list);
            ops.push(Op::ModifyDevice { id: c, after: Device { network_connections: list, ..before.clone() }, before });
            ops
        } else {
            Vec::new()
        };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}

/// The cables at a port of device `c` that has another name now, moved to that name. A port is renamed when its connection has
/// as many as before and only the text at its place changed.
fn cables_follow(doc: &Document, c: DeviceId, was: &[NetworkConnection], now: &[NetworkConnection]) -> Vec<Op> {
    let mut to: BTreeMap<String, NetworkText> = BTreeMap::new();
    if was.len() == now.len() {
        for (a, b) in was.iter().zip(now).filter(|(a, b)| a.ports.len() == b.ports.len()) {
            let kept = |p: &NetworkText| a.ports.iter().any(|x| port_key(x) == port_key(p));
            to.extend(a.ports.iter().zip(&b.ports).filter(|(_, b)| !kept(b)).map(|(a, b)| (port_key(a), b.clone())));
        }
    }
    let cables: BTreeSet<CableId> = to.keys().flat_map(|k| doc.cables_at_port(c, k)).collect();
    cables
        .into_iter()
        .filter_map(|k| {
            let cable = doc.cables().get(&k)?;
            let mut after = cable.clone();
            let ends = &mut *after.ends;
            for p in [&mut ends.from.port, &mut ends.to.port].into_iter().flatten().filter(|p| p.device == c) {
                if let Some(name) = to.get(&p.key()) {
                    p.port = name.clone();
                }
            }
            Op::modify_cable(k, cable, after)
        })
        .collect()
}

/// What to type for an address on a network of type `n`, shown while nothing is typed.
pub fn address_example(n: Option<NetworkType>) -> String {
    match n.map(NetworkType::address_form) {
        Some(AddressForm::Ip) => "192.168.0.10".into(),
        Some(AddressForm::Number(first, last)) => format!("{first}\u{2013}{last}"),
        Some(AddressForm::Any) | None => String::new(),
    }
}
