//! Which checks are about what a panel shows, asked in one place by every panel and list.
//!
//! # Semantics
//! - A check is about the object it points at, the objects its sentence names and the page it is on.
//! - A row of a net (two potentials joined, two numbers) is about every wire and connection point of that net, whichever of
//!   them it points at.
//! - A row that counts over the project is about each thing it counts ([`super::counted`]).
//! - A device has the rows of its connection points, of the lines that end on them and of its symbols; a wire those of its
//!   line; a cable those of its ends and cores.

use std::collections::BTreeSet;

use ecad_model::{ConnectionPointId, DeviceId, Document, NetKey, Subject};

use super::{About, Check, Fix, Kind, Object};
use crate::plc::PlcFix;

/// What a check can be about: an object of the project, or a net or a PLC channel, which have no stored id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    About(About),
    Net(NetKey),
    /// A channel of a PLC slot, which has no stored id.
    Channel(DeviceId, u32),
}

impl From<About> for Place {
    fn from(of: About) -> Self {
        Place::About(of)
    }
}

/// Whether the rows of `kind` are about a whole net.
fn of_a_net(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::JoinsPotentials
            | Kind::PotentialsToCheck
            | Kind::MixedPotentials
            | Kind::NeutralEarth
            | Kind::TwoFixed
            | Kind::SharedNumber
            | Kind::SinglePoint
            | Kind::UnknownName
    )
}

/// What `check` is about, beside what it counts.
pub(super) fn places(doc: &Document, check: &Check) -> Vec<Place> {
    let mut about = Vec::new();
    about.extend(check.object.about());
    about.extend(check.page.map(About::Page));
    check.said.names(&mut about);
    let mut out: Vec<Place> = about.into_iter().map(Place::About).collect();
    // A check on one channel is kept on its slot; its fix says which.
    if let Some(Fix::Plc(slot, PlcFix::ChannelTwice(i) | PlcFix::ChannelOver(i) | PlcFix::ClearTyped(i) | PlcFix::Rename(i))) = check.fix {
        out.push(Place::Channel(slot, i));
    }
    // One with nothing to mend it states the channel by the number shown.
    if let (Kind::ChannelRange | Kind::ChannelType, Object::Device(slot)) = (check.kind, check.object)
        && let Some(n) = check.said.number("channel")
    {
        out.push(Place::Channel(slot, n.saturating_sub(crate::plc::channels::first_number(doc, slot))));
    }
    if of_a_net(check.kind) {
        let conn = doc.connectivity();
        out.extend(
            match check.object {
                Object::Wire(w) => conn.net_of_conductor(w),
                Object::ConnectionPoint(t) => conn.net_of_connection_point(t),
                _ => None,
            }
            .map(Place::Net),
        );
    }
    out
}

/// Connection point `t` and the lines that end on it.
fn point(doc: &Document, t: ConnectionPointId) -> impl Iterator<Item = Place> {
    std::iter::once(About::ConnectionPoint(t)).chain(doc.routes_at(t).map(About::Route)).map(Place::About)
}

/// What one object of a panel brings with it.
pub(super) fn parts(doc: &Document, of: Place) -> Vec<Place> {
    let conn = doc.connectivity();
    let mut out = vec![of];
    let Place::About(of) = of else { return out };
    match of {
        About::Device(d) => {
            out.extend(doc.connection_points_of(d).flat_map(|(t, _)| point(doc, t)));
            out.extend(doc.representations_of(Subject::Device(d)).map(|(r, _)| Place::About(About::Symbol(r))));
        }
        About::Aid(a) => out.extend(doc.connection_points_of(a).flat_map(|(t, _)| point(doc, t))),
        About::ConnectionPoint(t) => {
            out.extend(point(doc, t));
            out.extend(conn.net_of_connection_point(t).map(Place::Net));
            let point = doc.connection_points().get(&t);
            out.extend(point.and_then(|p| Some(Place::Channel(p.device()?, u32::from(p.key.as_ref()?.channel()?.0)))));
        }
        About::Wire(w) => {
            out.extend(conn.net_of_conductor(w).map(Place::Net));
            let lines = crate::wires::routes::routes_of_wire(doc, w).into_iter();
            out.extend(lines.filter(|r| crate::wires::routes::wires_of_route(doc, *r).contains(&w)).map(|r| Place::About(About::Route(r))));
        }
        About::Route(r) => {
            for w in crate::wires::routes::wires_of_route(doc, r) {
                out.push(Place::About(About::Wire(w)));
                out.extend(conn.net_of_conductor(w).map(Place::Net));
            }
        }
        About::Cable(k) => {
            out.extend(doc.representations_of(Subject::Cable(k)).map(|(r, _)| Place::About(About::Symbol(r))));
            let cores = doc.cables().get(&k).into_iter().flat_map(|c| &c.cores);
            out.extend(cores.filter_map(|c| c.wire()).map(|w| Place::About(About::Wire(w))));
        }
        About::Enclosure(e) => {
            let items = doc.panel_items().iter().filter(|(_, i)| i.enclosure == e);
            out.extend(items.map(|(i, _)| Place::About(About::PanelItem(*i))));
        }
        _ => {}
    }
    out
}

/// What a panel shows, as the checks on it are looked for.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shown(BTreeSet<Place>);

impl Shown {
    /// The objects `of`, with what belongs to each.
    pub fn new(doc: &Document, of: impl IntoIterator<Item = impl Into<Place>>) -> Self {
        Shown(of.into_iter().flat_map(|a| parts(doc, a.into())).collect())
    }

    /// Whether `check` is about it.
    pub fn has(&self, doc: &Document, check: &Check) -> bool {
        check.said.counted().is_some_and(|c| self.0.iter().any(|p| c.has(p))) || places(doc, check).iter().any(|p| self.0.contains(p))
    }
}
