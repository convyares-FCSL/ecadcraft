//! What a device's network connections say in lists and headings, and their checks: an address its network does not take,
//! one address given twice on one network, a port with two cables, and a cable at a port that is gone. The data is [`ecad_model::objects::network`].

use ecad_model::naming::numbering::Places;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::network::{AddressForm, NetworkConnection, NetworkType, port_key};
use ecad_model::objects::plc::PlcType;
use ecad_model::{CableId, DeviceId, DeviceType, Document};

use crate::checks::{About, Check, Fill, Kind, Object, Sentence};

/// How many of the others at an address a row names.
const NAMED: usize = 3;

/// The network connections of device `c`, in order.
pub fn connections(doc: &Document, c: DeviceId) -> &[NetworkConnection] {
    doc.devices().get(&c).map(|d| d.network_connections.as_slice()).unwrap_or_default()
}

/// Whether a slot of type `t` is what joins its node to a network: a CPU, a bus coupler or a communication slot.
pub fn is_on_networks(t: &PlcType) -> bool {
    matches!(t, PlcType::Cpu(_) | PlcType::Coupler | PlcType::Communication(_))
}

/// The network connections a new device of type `t` starts with: a CPU, a bus coupler and a communication slot are on one
/// network, any other says so itself. No type states which or how many, so it is one, of the type most connections of the
/// project have, and with none to go by its network is blank. IO-Link and RS-232 are not counted: each runs between two devices only.
pub fn starting(doc: &Document, t: &DeviceType) -> Vec<NetworkConnection> {
    let DeviceType::PlcSlot(slot) = t else { return Vec::new() };
    if !is_on_networks(&slot.plc_type) {
        return Vec::new();
    }
    let mut counts: BTreeMap<NetworkType, usize> = BTreeMap::new();
    for (d, i) in doc.network_connections() {
        let network = connections(doc, d).get(i).and_then(|x| x.network);
        if let Some(n) = network.filter(|n| !matches!(n, NetworkType::IoLink | NetworkType::Rs232)) {
            *counts.entry(n).or_default() += 1;
        }
    }
    // Of two as common, the first in the list of types.
    let network = counts.into_iter().rev().max_by_key(|(_, n)| *n).map(|(t, _)| t);
    vec![NetworkConnection { network, ..NetworkConnection::default() }]
}

/// The network connections of node `r`: its slots', by slot number.
pub fn of_node(doc: &Document, r: DeviceId) -> impl Iterator<Item = (DeviceId, &NetworkConnection)> {
    doc.plc_slots(r).flat_map(move |c| connections(doc, c).iter().map(move |x| (c, x)))
}

/// What `of` says of each connection, in one line; one that says nothing is a dash beside those that do. None when no
/// connection says it.
pub fn line<'a>(list: impl IntoIterator<Item = &'a NetworkConnection>, of: impl Fn(&NetworkConnection) -> String) -> Option<String> {
    let all: Vec<String> = list.into_iter().map(of).collect();
    let or_dash = |v: &String| if v.is_empty() { "\u{2013}".to_string() } else { v.clone() };
    all.iter().any(|v| !v.is_empty()).then(|| all.iter().map(or_dash).collect::<Vec<_>>().join("; "))
}

/// A connection's address as people write it, empty when it has none.
pub fn address_words(x: &NetworkConnection) -> String {
    x.address.map(|a| a.to_string()).unwrap_or_default()
}

/// The rows of device `c`'s network addresses. The others at an address are read from the document's index.
pub(crate) fn checks(places: &mut Places<'_>, c: DeviceId, out: &mut Vec<Check>) {
    let doc = places.doc();
    let own = connections(doc, c);
    if own.iter().all(|x| x.address.is_none() && x.ports.is_empty()) {
        return;
    }
    let mut rows: Vec<(Kind, Sentence)> = Vec::new();
    let name = |d: DeviceId| Fill::name(About::Device(d), crate::devices::tags::tag_words(doc, d));
    for (n, x) in own.iter().enumerate() {
        let Some(address) = x.address else { continue };
        let network = || Fill::own(x.network_words());
        if let Some(form) = x.network.map(NetworkType::address_form).filter(|f| !f.takes(address)) {
            let said = match form {
                AddressForm::Number(first, last) => {
                    Sentence::new("{who}: {address} is not an address on {network}, which has numbers from {first} to {last}")
                        .with("first", u32::from(first))
                        .with("last", u32::from(last))
                }
                AddressForm::Ip | AddressForm::Any => {
                    Sentence::new("{who}: {address} is not a device's address on {network}, which has IP addresses such as 192.168.0.10")
                }
            };
            rows.push((Kind::NetworkAddressWrong, said.with("who", name(c)).with("address", address.to_string()).with("network", network())));
        }
        let place = x.place();
        if !place.is_addressed() {
            continue;
        }
        let others: Vec<Sentence> = doc
            .connections_at(&place)
            .filter(|other| *other != (c, n))
            .take(NAMED)
            .map(|(d, _)| Sentence::new("{subject}").with("subject", name(d)))
            .collect();
        if !others.is_empty() {
            let said = Sentence::new("{who}: {address} on {network} is also the address of {others}")
                .with("who", name(c))
                .with("address", address.to_string())
                .with("network", network())
                .with("others", Fill::Saids(others));
            rows.push((Kind::NetworkAddressTwice, said));
        }
    }
    let mut said: BTreeSet<String> = BTreeSet::new();
    for port in own.iter().flat_map(|x| &x.ports) {
        let key = port_key(port);
        let cables = doc.cables_at_port(c, &key);
        if cables.len() < 2 || !said.insert(key) {
            continue;
        }
        let tags = cables.iter().map(|k| Sentence::new("{subject}").with("subject", Fill::own(crate::cables::cable_title(doc, *k)))).collect();
        let row = Sentence::new("{who} {port} has {n} cables: {cables}")
            .with("who", name(c))
            .with("port", Fill::own(port.to_string()))
            .with("n", cables.len())
            .with("cables", Fill::Saids(tags));
        rows.push((Kind::NetworkPortTwice, row));
    }
    if rows.is_empty() {
        return;
    }
    let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
    out.extend(rows.into_iter().map(|(kind, said)| Check { kind, page, at, object: Object::Device(c), said, fix: None }));
}

/// A row for each end of cable `k` at a port its device does not have, or of a device that is gone; at the device's symbol.
pub(crate) fn cable_checks(places: &mut Places<'_>, k: CableId, out: &mut Vec<Check>) {
    let doc = places.doc();
    let Some(cable) = doc.cables().get(&k) else { return };
    for p in [&cable.ends.from.port, &cable.ends.to.port].into_iter().flatten() {
        let device = doc.devices().get(&p.device);
        if device.is_some_and(|d| d.network_connections.iter().flat_map(|x| &x.ports).any(|x| port_key(x) == p.key())) {
            continue;
        }
        let said = match device {
            Some(_) => Sentence::new("{cable} is at port {port} of {who}, which has no such port")
                .with("who", Fill::name(About::Device(p.device), crate::devices::tags::tag_words(doc, p.device))),
            None => Sentence::new("{cable} is at port {port} of a device that is gone"),
        };
        let said = said.with("cable", Fill::own(crate::cables::cable_title(doc, k))).with("port", Fill::own(p.port.to_string()));
        let (page, at) = crate::symbols::reps::goto_place_in(places, p.device).map_or((None, None), |(page, at)| (Some(page), at));
        out.push(Check { kind: Kind::NetworkPortGone, page, at, object: Object::Cable(k), said, fix: None });
    }
}
