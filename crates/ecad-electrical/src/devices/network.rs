//! What a device's network connections say in lists and headings, and their checks: an address its network does not take,
//! and one address given twice on one network. The data is [`ecad_model::objects::network`].

use ecad_model::naming::numbering::Places;
use ecad_model::objects::network::{AddressForm, NetworkConnection, NetworkType};
use ecad_model::{DeviceId, Document};

use crate::checks::{About, Check, Fill, Kind, Object, Sentence};

/// How many of the others at an address a row names.
const NAMED: usize = 3;

/// The network connections of device `c`, in order.
pub fn connections(doc: &Document, c: DeviceId) -> &[NetworkConnection] {
    doc.devices().get(&c).map(|d| d.network_connections.as_slice()).unwrap_or_default()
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
    if own.iter().all(|x| x.address.is_none()) {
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
    if rows.is_empty() {
        return;
    }
    let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
    out.extend(rows.into_iter().map(|(kind, said)| Check { kind, page, at, object: Object::Device(c), said, fix: None }));
}
