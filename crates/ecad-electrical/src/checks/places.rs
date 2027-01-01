//! Where a check's subject is on the drawing, and how it is named in a row.

use super::drawn_at::first_page;
use super::*;

pub(crate) use super::drawn_at::connection_point_place;

/// The words of each net's wires, worked out once in a pass over the wires or the lines: to name a wire of a net with no number goes
/// through every point of it, so a rail would be gone through once for each of its wires. Made for one pass over one
/// document, and not kept.
#[derive(Debug, Default)]
pub(crate) struct NetNames {
    of: std::cell::RefCell<BTreeMap<NetKey, Named>>,
}

/// What the wires of one net are called.
#[derive(Debug)]
struct Named {
    /// The number each of them shows.
    numbers: BTreeMap<WireId, String>,
    /// The first device point of the net, which names a wire with no number; worked out for the first such wire.
    point: std::cell::OnceCell<String>,
}

impl NetNames {
    /// The number that wire `w` of net `id` shows, or the net's first device point.
    fn words(&self, doc: &Document, id: NetKey, net: &NetData, w: WireId) -> String {
        if let Some(number) = wiring::number_at_once(doc, net, w) {
            return number.to_string();
        }
        let mut of = self.of.borrow_mut();
        let named = of.entry(id).or_insert_with(|| Named { numbers: wiring::shown_on(doc, net).into_iter().collect(), point: Default::default() });
        let point = || named.point.get_or_init(|| wires::words::net_points(doc, net).first().cloned().unwrap_or_default());
        named.numbers.get(&w).unwrap_or_else(point).clone()
    }
}

/// Where a conductor is: the first page in book order of the routes drawing it
/// ([`wires::routes::routes_of_wire`]) and the midpoint of that route's longest segment, or where a given
/// end is drawn.
pub(crate) fn conductor_place(doc: &Document, c: WireId, end: Option<End>) -> (Option<PageId>, Option<Pt>) {
    if let (Some(e), Some(w)) = (end, doc.wires().get(&c)) {
        let ends = wires::routes::drawn_ends_at(doc, w.end(e));
        let page = first_page(doc, ends.iter().map(|(p, _)| *p));
        return ends.into_iter().find(|(p, _)| Some(*p) == page).map_or((None, None), |(p, a)| (Some(p), Some(a)));
    }
    let routes: Vec<RouteId> = wires::routes::routes_of_wire(doc, c);
    let drawn = || routes.iter().filter_map(|r| doc.routes().get(r));
    let page = first_page(doc, drawn().map(|r| r.page));
    let Some(r) = drawn().find(|r| Some(r.page) == page) else { return (None, None) };
    (Some(r.page), wires::labels::longest_segment(&r.points).map(|(a, b)| Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)))
}

/// Where a route is: its page and the midpoint of its longest segment, or a given end.
pub(crate) fn route_place(doc: &Document, r: RouteId, end: Option<End>) -> (Option<PageId>, Option<Pt>) {
    let Some(route) = doc.routes().get(&r) else { return (None, None) };
    let v = &route.points;
    let at = match end {
        Some(End::A) => v.first().copied(),
        Some(End::B) => v.last().copied(),
        None => wires::labels::longest_segment(v).map(|(a, b)| Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)),
    };
    (Some(route.page), at)
}

/// A route's sentence: the words of the wire it stands for, else `a wire with no connection point`.
pub(super) fn route_sentence(doc: &Document, names: &NetNames, r: RouteId) -> Sentence {
    wires::routes::wire_of_route(doc, r).map_or_else(|| Sentence::new("a wire with no connection point"), |w| conductor_sentence(doc, names, w))
}

/// A conductor's sentence: its cable and core, or the number it shows.
pub(super) fn conductor_sentence(doc: &Document, names: &NetNames, c: WireId) -> Sentence {
    if let Some(k) = doc.cables_of(c).first() {
        let core = doc.cables().get(k).and_then(|x| x.cores.iter().find(|m| m.wire() == Some(c))).and_then(|m| m.label_str().map(str::to_string));
        let tag = crate::cables::cable_title(doc, *k);
        return match core.filter(|c| !c.is_empty()) {
            Some(core) => Sentence::new("Cable {tag} {core}").with("tag", Fill::own(tag)).with("core", Fill::own(core)),
            None => Sentence::new("Cable {tag}").with("tag", Fill::own(tag)),
        };
    }
    let conn = doc.connectivity();
    Sentence::subject(Fill::own(conn.net_of_conductor(c).and_then(|id| Some(names.words(doc, id, conn.net(id)?, c))).unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::{ConductorId, ConnectionPoint, Device, DeviceId, NetId, Wire};

    /// Device 1 with point `hub` and `wires` points, each wired to the hub; no wire number.
    fn rail(hub: &str, wires: u128) -> Document {
        let mut doc = Document::default();
        doc.edit_parts(|p| {
            p.devices.insert(DeviceId(1), Device::default());
            for i in 0..=wires {
                let label = if i == 0 { hub.to_string() } else { format!("P{i}") };
                let point = ConnectionPoint {
                    owner: DeviceId(1).into(),
                    label: Some(label.parse().unwrap()),
                    key: None,
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    role: None,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                };
                p.connection_points.insert(ConnectionPointId(i), point);
                if i > 0 {
                    p.wires.insert(WireId(i), Wire::new(NetId(1), ConductorId(i), ConnectionPointId(0), ConnectionPointId(i)));
                }
            }
        });
        doc
    }

    #[test]
    fn a_net_with_no_number_is_gone_through_once_for_all_its_wires() {
        let (doc, other) = (rail("A1", 20), rail("A2", 20));
        let said = |names: &NetNames, doc: &Document, w| conductor_sentence(doc, names, WireId(w)).to_string();
        let names = NetNames::default();
        assert!(said(&names, &doc, 1).ends_with(":A1"), "{}", said(&names, &doc, 1));
        // The same net of another document has another first point: what was worked out is used, and the net is not read again.
        assert!((2..=20).all(|w| said(&names, &other, w).ends_with(":A1")));
        assert!(said(&NetNames::default(), &other, 2).ends_with(":A2"));
    }

    /// Numbered one per wire, a wire is never called by the number of another one on its net.
    #[test]
    fn a_wire_with_no_number_is_not_called_by_its_neighbours() {
        let mut doc = rail("A1", 2);
        doc.edit_parts(|p| {
            p.settings.wiring.number_by = wiring::NumberBy::Conductor;
            let wire = p.wires.get_mut(&WireId(1)).unwrap();
            wire.number = Some(ecad_model::objects::wire::WireNumber { text: "N7".parse().unwrap(), kind: Default::default() });
        });
        let said = |w| conductor_sentence(&doc, &NetNames::default(), WireId(w)).to_string();
        assert_eq!(said(1), "N7");
        assert!(said(2).ends_with(":A1"), "{}", said(2));
    }
}
