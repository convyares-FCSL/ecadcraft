//! What the inspector reads about one selected device to lay
//! its Device and Symbol levels out: the bands' words, the rows of Symbols, the
//! connections, the symbol's placement and the size each text slot takes. A plain copy built
//! with the inspector's other rows (the same update map); nothing here writes.

use ecad_text_macros::tr;
use std::collections::BTreeSet;

use ecad_model::look::TextKind;
use ecad_model::{ConnectionPointId, DeviceId, Document, ObjectRef, PageId, RepresentationId};

/// At most this many rows in "Where it is drawn" and "Connections" (hostile files can hold
/// thousands; the full lists are in Project).
pub(crate) const MAX_ROWS: usize = 64;
/// At most this many names of other connection points on one connection row.
const MAX_OTHERS: usize = 3;

/// One row of "Connections": a connection point, its wire and what else is on that wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnRow {
    pub pin: String,
    /// `wire 24V-04`; `not connected`.
    pub wire: String,
    /// No wire reaches the connection point.
    pub open: bool,
    /// `-S02:14, -K01:14`.
    pub others: String,
    /// The connection point is drawn on the selected symbol (the Symbol level lists these; Device counts all).
    pub on_symbol: bool,
}

/// One row of the Symbol level's "Connection points": a point drawn on the selected symbol, and what is set on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointRow {
    /// Its label (its key when it has none): what the commands call it.
    pub name: String,
    /// How many wires it takes.
    pub takes: usize,
    pub role: Option<ecad_model::PointRole>,
    pub polarity: Option<ecad_model::Polarity>,
    /// Marked not used.
    pub not_used: bool,
    /// The heading over the group it belongs to.
    pub heading: Option<String>,
    /// Whether a line ends on it: a wired point is not marked.
    pub wired: bool,
}

/// One row of "Linked devices": the device at the other end of a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRow {
    pub link: ecad_model::LinkId,
    pub tag: String,
    pub description: String,
    /// What joins them, in the language shown; empty when they just belong together.
    pub kind: &'static str,
    /// The symbol a click goes to; `None` for a device that is not drawn.
    pub rep: Option<RepresentationId>,
}

/// The selected symbol's placement, read from the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub x: f64,
    pub y: f64,
    /// Degrees, 0 to 360.
    pub rotation: f64,
    pub mirror: bool,
}

/// What the inspector shows about one device and its selected symbol.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DeviceDetails {
    pub component: Option<DeviceId>,
    pub rep: Option<RepresentationId>,
    pub tag: String,
    pub description: String,
    /// `coil A1–A2`, `Power supply L, N, PE, +, -`.
    pub symbol_words: String,
    /// `2/D4`.
    pub place: String,
    /// The symbol's name (`Contactor / relay coil`).
    pub symbol_name: String,
    /// The standard's name (`IEC`).
    pub standard: String,
    pub drawn: Vec<crate::references::drawn::DrawnRow>,
    /// How many rows of [`DeviceDetails::drawn`] are drawn.
    pub drawn_count: usize,
    pub connections: Vec<ConnRow>,
    /// The devices linked with it.
    pub links: Vec<LinkRow>,
    /// The points drawn on the selected symbol, each once.
    pub points: Vec<PointRow>,
    /// It passes power from a supply side to its outputs (a power supply, a transformer, a breaker), so its points have a side.
    pub has_sides: bool,
    pub placed: Option<Placed>,
    /// The device's connection points (its own checks are about these or the device).
    pub connection_points: BTreeSet<ConnectionPointId>,
    /// Those drawn on the selected symbol (their checks are the Symbol level's).
    pub on_symbol: BTreeSet<ConnectionPointId>,
    /// The size each text slot takes (`2.5 B`), by kind.
    pub sizes: Vec<(TextKind, String)>,
    /// The selected symbol's own description (a contact: what it switches), empty when none.
    pub symbol_description: String,
    /// The selected symbol is locked in place.
    pub locked: bool,
    /// The selected symbol is an additional main symbol: it can be made the main one.
    pub additional: bool,
    /// Its device's contact table's stored offset from the head (mm), when it was moved there.
    pub table_offset: Option<(f64, f64)>,
}

/// A size as the Symbol level shows it: `2.5` and ` B` when bold.
pub(crate) fn size_words(s: &ecad_model::look::TextStyle) -> String {
    let h = (s.height * 100.0).round() / 100.0;
    let bold = matches!(s.weight, ecad_model::objects::styles::text::Weight::Bold);
    format!("{h}{}", if bold { " B" } else { "" })
}

/// The devices linked with `c`, by tag.
fn links(doc: &Document, c: DeviceId, deps: &mut BTreeSet<ObjectRef>) -> Vec<LinkRow> {
    let mut rows = Vec::new();
    for (link, l) in doc.links_of(c).take(MAX_ROWS) {
        let other = l.other(c);
        deps.insert(ObjectRef::Device(other));
        let first = || doc.representations_of(ecad_model::Subject::Device(other)).next().map(|(r, _)| r);
        rows.push(LinkRow {
            link,
            tag: ecad_electrical::devices::tags::tag_words(doc, other),
            description: doc.devices().get(&other).and_then(|x| x.description.as_ref()).map(ToString::to_string).unwrap_or_default(),
            kind: if l.kind == ecad_model::LinkKind::BelongTogether { "" } else { crate::text::label(l.kind.label()) },
            rep: ecad_electrical::symbols::reps::head(doc, other).or_else(first),
        });
    }
    rows.sort_by_cached_key(|r| ecad_electrical::references::devices::table::natural_key(&r.tag));
    rows
}

/// Build the details of device `c` with symbol `rep` of it selected, if one is, adding what they read to `deps`.
pub(crate) fn build(doc: &Document, c: DeviceId, rep: Option<RepresentationId>, kinds: &[TextKind], deps: &mut BTreeSet<ObjectRef>) -> DeviceDetails {
    let mut d = DeviceDetails { component: Some(c), rep, ..DeviceDetails::default() };
    d.tag = ecad_electrical::devices::tags::tag_words(doc, c);
    d.description = doc.devices().get(&c).and_then(|x| x.description.as_ref()).map(|t| t.to_string()).unwrap_or_default();
    d.standard = doc.standard().map_or_else(|| "IEC".to_string(), |s| s.header.name.to_string());
    let dev = ecad_electrical::references::devices::classify::device(doc, c);
    let mut places = ecad_electrical::references::devices::places::Places::new(doc);
    let place_of = |places: &mut ecad_electrical::references::devices::places::Places<'_>, r: &ecad_model::Representation| {
        places.text(r.page, ecad_electrical::references::devices::classify::anchor(doc, r))
    };
    if let Some((rep, r)) = rep.and_then(|rep| Some((rep, doc.representations().get(&rep)?))) {
        deps.insert(ObjectRef::Page(r.page));
        d.symbol_name = ecad_electrical::devices::tags::rep_definition(doc, r)
            .map_or_else(|| tr!("inspector.details.drawn_symbol").to_string(), |(d, _)| crate::text::label(&d.name).to_string());
        // A coil and a contact are read across their numbers (`A1–A2`); any other symbol's points are a list.
        let labels = crate::references::drawn::rep_labels(doc, c, r);
        let (role, points) = if dev.head == Some(rep) && ecad_electrical::references::devices::classify::has_coil(doc, c) {
            (tr!("inspector.details.coil").to_string(), crate::references::drawn::pins(&labels))
        } else if dev.children.contains(&rep) {
            (tr!("inspector.details.contact").to_string(), crate::references::drawn::pins(&labels))
        } else {
            (d.symbol_name.clone(), labels.join(", "))
        };
        d.symbol_words = if labels.is_empty() { role } else { format!("{role} {points}") };
        d.place = place_of(&mut places, r);
        d.additional = r.role.part() == Some(ecad_model::PartRole::Additional);
        d.symbol_description = r.description.as_ref().map(ToString::to_string).unwrap_or_default();
        d.locked = r.locked;
        d.table_offset = match doc.devices().get(&c).map(|x| &x.device_type) {
            Some(ecad_model::DeviceType::Switching(s)) => match s.contact_table {
                Some(ecad_model::objects::devices::ContactTable::At { dx, dy }) => Some((dx, dy)),
                _ => None,
            },
            _ => None,
        };
        d.placed = r.items.first().and_then(|i| doc.items().get(i)).and_then(|i| match &i.kind {
            ecad_model::ItemKind::Symbol(s) if s.placement.origin.is_finite() && s.placement.rotation.is_finite() => Some(Placed {
                x: s.placement.origin.x,
                y: s.placement.origin.y,
                rotation: ecad_model::geometry::units::Degrees::from(s.placement.rotation).0.rem_euclid(360.0),
                mirror: s.placement.mirror,
            }),
            _ => None,
        });
        let scope = ecad_model::registry::Scope::symbol(doc, rep);
        d.sizes = kinds.iter().map(|k| (*k, size_words(&ecad_drawing_style::text::text_style_at(doc, *k, scope)))).collect();
    }
    let (drawn, drawn_count) = crate::references::drawn::rows(doc, c, rep, &dev, &mut places, deps);
    d.drawn = drawn;
    d.drawn_count = drawn_count;
    d.links = links(doc, c, deps);
    d.has_sides = doc.devices().get(&c).is_some_and(|x| matches!(x.device_type, ecad_model::DeviceType::PowerSupply(_)))
        || ecad_electrical::circuits::trace::is_protective_component(doc, c);
    // Connections: each connection point, its net's wire number and the other points on it, and whether it is
    // drawn on the selected symbol.
    let conn = doc.connectivity();
    let on_rep: BTreeSet<ConnectionPointId> = rep
        .and_then(|r| doc.representations().get(&r))
        .map(|r| ecad_model::connectivity::derive::connection_point_positions(doc, r.page))
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, r, _)| Some(*r) == rep)
        .map(|(t, _, _)| t)
        .collect();
    let mut points: Vec<(ConnectionPointId, String)> =
        doc.connection_points_of(c).take(MAX_ROWS).map(|(t, x)| (t, x.label.as_ref().map_or_else(|| "?".into(), ToString::to_string))).collect();
    points.sort_by_key(|p| ecad_electrical::references::devices::table::natural_key(&p.1));
    for (t, pin) in points {
        d.connection_points.insert(t);
        let net = conn.net_of_connection_point(t).and_then(|n| conn.net(n));
        let on_symbol = on_rep.contains(&t);
        if on_symbol {
            d.on_symbol.insert(t);
            let name = ecad_electrical::devices::merge::label_of(doc, t);
            // A terminal shows one point on several sides.
            if let Some(x) = doc.connection_points().get(&t).filter(|_| !d.points.iter().any(|p| p.name == name)) {
                let wired = ecad_electrical::devices::commands::point_not_used::wired;
                let wired = doc.connection_points_of(c).any(|(o, _)| wired(doc, o) && ecad_electrical::devices::merge::label_of(doc, o) == name);
                d.points.push(PointRow {
                    name,
                    takes: x.accepts.get(),
                    role: doc.point_role(t),
                    polarity: x.polarity,
                    not_used: x.not_used,
                    heading: x.heading.as_ref().map(ToString::to_string),
                    wired,
                });
            }
        }
        let Some(net) = net else {
            d.connections.push(ConnRow { pin, wire: tr!("inspector.details.not_connected").into(), open: true, others: String::new(), on_symbol });
            continue;
        };
        deps.extend(net.wires.iter().take(MAX_ROWS).map(|w| ObjectRef::Wire(*w)));
        let open = net.wires.is_empty();
        let wire = match ecad_model::connectivity::wiring::net_number(doc, net) {
            Some(n) => tr!("inspector.details.wire_n", n = n.to_string()),
            None if open => tr!("inspector.details.not_connected").into(),
            None => "wire".into(),
        };
        let mut others = Vec::new();
        let mut more = 0usize;
        for o in net.connection_points.iter().filter(|o| **o != t) {
            let Some(ot) = doc.connection_points().get(o) else { continue };
            let Some(oc) = ot.device() else { continue };
            deps.insert(ObjectRef::Device(oc));
            // Junctions and other untagged helpers are not named.
            let Some(tag) = ecad_electrical::devices::tags::tag_of(doc, oc) else { continue };
            if others.len() < MAX_OTHERS {
                others.push(format!("{tag}:{}", ot.label.as_deref().unwrap_or("?")));
            } else {
                more += 1;
            }
        }
        let mut others = others.join(", ");
        if more > 0 {
            others.push_str(&format!(" +{more}"));
        }
        d.connections.push(ConnRow { pin, wire, open, others, on_symbol });
    }
    d
}

/// The page a symbol is on (for the header of a page).
pub(crate) fn page_words(doc: &Document, page: PageId) -> (String, String) {
    let number = ecad_model::document::book::page_number(doc, page);
    let title = doc.pages().get(&page).map(|p| p.title.to_string()).unwrap_or_default();
    (number, title)
}
