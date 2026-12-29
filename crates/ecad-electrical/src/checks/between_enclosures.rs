//! A wire that runs from one enclosure to another and is in no cable: what runs between enclosures is a cable.
//!
//! # Semantics
//! - An end is in the enclosure its device is in, as the Heat budget and the panel lists find it
//!   ([`crate::panel::way_to_enclosure`]): that of the device's location, else the nearest one above, so a door and a mounting
//!   plate are their enclosure's.
//! - An end with no location, or with no enclosure at it or above it, is not judged. Nor is one on a busbar; on a connector
//!   half with no location of its own, since a connector may join two enclosures; or on another device of which a part has
//!   a location of its own.
//!
//! This module reads the document; it changes nothing.

use std::cell::RefCell;

use super::places::{NetNames, conductor_place, conductor_sentence};
use super::*;
use crate::symbols::Side;
use ecad_model::{DeviceType, LocationId, PartPlace};

/// The enclosure each location is in, by the enclosure's own location: read once for each that is asked for.
#[derive(Debug, Default)]
pub(crate) struct Enclosures {
    of: RefCell<BTreeMap<LocationId, Option<LocationId>>>,
}

impl Enclosures {
    fn at(&self, doc: &Document, l: LocationId) -> Option<LocationId> {
        *self.of.borrow_mut().entry(l).or_insert_with(|| crate::panel::way_to_enclosure(doc, l).last().copied())
    }

    /// The enclosure a wire's end at connection point `t` is in; none where it is not judged.
    fn at_point(&self, doc: &Document, t: ConnectionPointId) -> Option<LocationId> {
        let c = doc.connection_points().get(&t)?.device()?;
        let d = doc.devices().get(&c)?;
        let location = match &d.device_type {
            DeviceType::Busbar(_) => None,
            DeviceType::Connector(_) => {
                let half = match crate::connectors::side_of(doc, t)? {
                    Side::Socket => PartPlace::Socket,
                    Side::Plug => PartPlace::Plug,
                    Side::Both => return None,
                };
                d.part_locations.get(&half).copied()
            }
            _ if !d.part_locations.is_empty() => None,
            _ => crate::locations::location_id(doc, c),
        };
        self.at(doc, location?)
    }
}

/// The row of wire `w` when it runs between two enclosures and is in no cable.
pub(crate) fn wire_check(doc: &Document, enclosures: &Enclosures, names: &NetNames, w: WireId) -> Option<Check> {
    let wire = doc.wires().get(&w).filter(|x| x.busbar.is_none())?;
    let ([a, b], [from, to]) = (wire.ends, wire.ends.map(|t| enclosures.at_point(doc, t)));
    let (from, to) = (from?, to?);
    if from == to || !doc.cables_of(w).is_empty() {
        return None;
    }
    let point = |t| Fill::own(wires::words::point_words(doc, t));
    let enclosure = |l: LocationId| Fill::name(About::Location(l), doc.project().location_designation(l).unwrap_or_default());
    let (page, at) = conductor_place(doc, w, None);
    let said = Sentence::new("{wire} runs from {a} in {from} to {b} in {to} and is in no cable: put it in a cable, or correct a location")
        .with("wire", Fill::own(conductor_sentence(doc, names, w)))
        .with("a", point(a))
        .with("from", enclosure(from))
        .with("b", point(b))
        .with("to", enclosure(to));
    Some(Check { kind: Kind::WireBetweenEnclosures, page, at, object: Object::Wire(w), said, fix: None })
}

/// The enclosure of every location that is in one: when another, the ends of the wires there are in another too.
pub(crate) fn by_location(doc: &Document) -> BTreeMap<LocationId, LocationId> {
    if doc.enclosures().is_empty() {
        return BTreeMap::new();
    }
    let e = Enclosures::default();
    doc.project().locations.iter().filter_map(|l| Some((l.id, e.at(doc, l.id)?))).collect()
}

/// The wires at the devices whose location's enclosure differs between `was` and `now`.
pub(crate) fn wires_moved(doc: &Document, was: &BTreeMap<LocationId, LocationId>, now: &BTreeMap<LocationId, LocationId>) -> BTreeSet<WireId> {
    if was == now {
        return BTreeSet::new();
    }
    let differs = |l: &LocationId| was.get(l) != now.get(l);
    let moved = doc.devices().iter().filter(|(c, d)| crate::locations::location_id(doc, **c).iter().chain(d.part_locations.values()).any(differs));
    moved.flat_map(|(c, _)| wires_at(doc, *c)).collect()
}

/// The wires at the points of device `c`.
pub(crate) fn wires_at(doc: &Document, c: DeviceId) -> impl Iterator<Item = WireId> + '_ {
    doc.connection_points_of(c).flat_map(|(t, _)| doc.ends_at(t)).map(|(w, _)| w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::document::book::Place;
    use ecad_model::geometry::units::Mm;
    use ecad_model::objects::devices::{Busbar, Connector, Load};
    use ecad_model::objects::panel::{Enclosure, Size2, Size3};
    use ecad_model::{ConductorId, ConnectionPoint, Device, EnclosureId, ListEntry, NetId, Wire};

    /// +CP1 and +CP2 with an enclosure each, a door under +CP1 and +FIELD with none.
    const PLACES: [(&str, Option<u128>); 4] = [("+CP1", None), ("+CP2", None), ("+DOOR", Some(1)), ("+FIELD", None)];

    /// The enclosures the ends of one wire are in, between a load in `PLACES[0]` and `device` in `PLACES[at]`, and its row.
    fn row(device: Device, at: usize) -> Option<String> {
        let mut doc = Document::default();
        doc.edit_parts(|p| {
            for (i, (tag, parent)) in (1u128..).zip(PLACES) {
                p.project.locations.push(ListEntry { parent: parent.map(LocationId), ..ListEntry::new(LocationId(i), tag.parse().unwrap()) });
            }
            for i in [1, 2] {
                let size = Size3 { width: Mm(600.0), height: Mm(800.0), depth: Mm(250.0) };
                p.enclosures.insert(EnclosureId(i), Enclosure::new(LocationId(i), size, Size2 { width: Mm(500.0), height: Mm(700.0) }));
            }
            let lamp = Device { device_type: DeviceType::Load(Load::default()), location: Place::Manual(LocationId(1)), ..Device::default() };
            let connector = matches!(device.device_type, DeviceType::Connector(_));
            let there = Device { location: Place::Manual(LocationId(1 + at as u128)), ..device };
            for (id, d) in [(1, lamp), (2, there)] {
                p.devices.insert(DeviceId(id), d);
                let point = ConnectionPoint {
                    owner: DeviceId(id).into(),
                    label: Some("1".parse().unwrap()),
                    key: (id == 2 && connector).then(|| ".p".parse().unwrap()),
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    role: None,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                };
                p.connection_points.insert(ConnectionPointId(id), point);
            }
            p.wires.insert(WireId(1), Wire::new(NetId(1), ConductorId(1), ConnectionPointId(1), ConnectionPointId(2)));
        });
        wire_check(&doc, &Enclosures::default(), &NetNames::default(), WireId(1)).map(|c| c.which())
    }

    fn a(device_type: DeviceType) -> Device {
        Device { device_type, ..Device::default() }
    }

    #[test]
    fn an_end_is_in_the_nearest_enclosure_above_it_and_not_judged_where_there_is_none() {
        let load = || a(DeviceType::Load(Load::default()));
        assert_eq!(row(load(), 0), None);
        assert!(row(load(), 1).is_some_and(|r| r.contains(" in +CP1 to ") && r.contains(" in +CP2 and is in no cable")));
        assert_eq!(row(load(), 2), None, "a door is its enclosure's");
        assert_eq!(row(load(), 3), None, "no enclosure there");
    }

    #[test]
    fn what_may_join_two_enclosures_is_not_judged_until_it_says_where_it_is() {
        assert_eq!(row(a(DeviceType::Busbar(Busbar::default())), 1), None);
        let connector = || a(DeviceType::Connector(Connector { mating: true, ..Connector::default() }.into()));
        assert_eq!(row(connector(), 1), None, "either half may be in either");
        let half = |l| Device { part_locations: [(PartPlace::Plug, LocationId(l))].into(), ..connector() };
        assert_eq!(row(half(1), 1), None, "its plug is in the first");
        assert!(row(half(2), 1).is_some());
        let part = PartPlace::parse("contact").unwrap();
        let load = Device { part_locations: [(part, LocationId(1))].into(), ..a(DeviceType::Load(Load::default())) };
        assert_eq!(row(load, 1), None, "a part of it is elsewhere");
    }
}
