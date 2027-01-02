//! What the inspector reads about one selected device to lay
//! its Device and Symbol levels out: the bands' words, the rows of Symbols, the
//! connection points, the symbol's placement and the size each text slot takes. A plain copy built
//! with the inspector's other rows (the same update map); nothing here writes.

use ecad_text_macros::tr;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::look::TextKind;
use ecad_model::{ConnectionPointId, DeviceId, Document, ObjectRef, PageId, RepresentationId};

/// At most this many rows in "Where it is drawn" and "Connection points" (hostile files can hold
/// thousands; the full lists are in Project).
pub(crate) const MAX_ROWS: usize = 64;
/// A device a connection point goes to, once whatever the number of its points it goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbour {
    /// Its tag and those points (`-X1:3, 4`).
    pub words: String,
    /// The symbol a click goes to; `None` for one that is not drawn.
    pub rep: Option<RepresentationId>,
}

/// What a point does with a test pulse.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PointPulse {
    /// The number shown of the PLC channel it is a point of: the channel has the pulse then.
    pub channel: Option<u32>,
    pub now: Option<ecad_electrical::wires::pulses::Shown>,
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
    /// What it does with a test pulse; `None` for a point that only passes a wire on (a terminal's, a connector's).
    pub pulse: Option<PointPulse>,
    /// The heading over the group it belongs to.
    pub heading: Option<String>,
    /// Whether a line ends on it: a wired point is not marked.
    pub wired: bool,
    /// The numbers of its wires, each once (`24V-04`).
    pub wire: String,
    /// The devices it goes to, each once.
    pub goes_to: Vec<Neighbour>,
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
    /// The standard's name (`ISO`).
    pub standard: String,
    pub drawn: Vec<crate::references::drawn::DrawnRow>,
    /// How many rows of [`DeviceDetails::drawn`] are drawn.
    pub drawn_count: usize,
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
    /// The project's length unit, which lengths are typed in.
    pub unit: ecad_model::LengthUnit,
    /// The selected symbol is locked in place.
    pub locked: bool,
    /// What the selected symbol draws here, where its symbol draws itself.
    pub draws: Option<ecad_electrical::symbols::draws::Shown>,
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
    d.standard = doc.standard_layers().next().map(|(_, l)| l.name.to_string()).unwrap_or_default();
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
            // A terminal shows one point on several sides: its label is read once.
            let mut seen = BTreeSet::new();
            (d.symbol_name.clone(), labels.iter().filter(|l| seen.insert(*l)).cloned().collect::<Vec<_>>().join(", "))
        };
        d.symbol_words = if labels.is_empty() { role } else { format!("{role} {points}") };
        d.place = place_of(&mut places, r);
        d.additional = r.role.part() == Some(ecad_model::PartRole::Additional);
        d.locked = r.locked;
        d.draws = ecad_electrical::symbols::draws::shown(doc, r);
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
        d.unit = doc.settings().length_unit;
        d.sizes = kinds.iter().map(|k| (*k, size_words(&ecad_drawing_style::text::text_style_at(doc, *k, scope)))).collect();
    }
    let (drawn, drawn_count) = crate::references::drawn::rows(doc, c, rep, &dev, &mut places, deps);
    d.drawn = drawn;
    d.drawn_count = drawn_count;
    d.links = links(doc, c, deps);
    d.has_sides = doc.devices().get(&c).is_some_and(|x| matches!(x.device_type, ecad_model::DeviceType::PowerSupply(_)))
        || ecad_electrical::circuits::trace::is_protective_component(doc, c);
    // Every point of the device for the checks; a row for each point drawn on the selected symbol, with its wires.
    let on_rep: BTreeSet<ConnectionPointId> = rep
        .and_then(|r| doc.representations().get(&r))
        .map(|r| ecad_model::connectivity::derive::connection_point_positions(doc, r.page))
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, r, _)| Some(*r) == rep)
        .map(|(t, _, _)| t)
        .collect();
    // A terminal shows one point on several sides: the points of one name are one row.
    let mut named: BTreeMap<String, Vec<ConnectionPointId>> = BTreeMap::new();
    for (t, _) in doc.connection_points_of(c).take(MAX_ROWS) {
        d.connection_points.insert(t);
        named.entry(ecad_electrical::devices::merge::label_of(doc, t)).or_default().push(t);
        if on_rep.contains(&t) {
            d.on_symbol.insert(t);
        }
    }
    let passes_on = doc.devices().get(&c).is_none_or(|x| {
        use ecad_model::DeviceType as D;
        matches!(x.device_type, D::TerminalStrip(_) | D::Connector(_) | D::Busbar(_))
    });
    for (name, points) in named {
        let shown = points.iter().copied().find(|t| on_rep.contains(t));
        let Some((t, x)) = shown.and_then(|t| Some((t, doc.connection_points().get(&t)?))) else { continue };
        let (wire, goes_to) = goes(doc, &points, deps);
        d.points.push(PointRow {
            name,
            takes: x.accepts.get(),
            role: doc.point_role(t),
            polarity: x.polarity,
            not_used: x.not_used,
            pulse: (!passes_on).then(|| match ecad_electrical::plc::channels::point_of(doc, t) {
                Some((i, _)) => PointPulse {
                    channel: Some(i.saturating_add(ecad_electrical::plc::channels::first_number(doc, c))),
                    now: ecad_electrical::wires::pulses::of_channel(doc, c, i),
                },
                None => PointPulse { channel: None, now: x.test_pulse.as_ref().map(|p| ecad_electrical::wires::pulses::Shown::of(doc, p)) },
            }),
            heading: x.heading.as_ref().map(ToString::to_string),
            wired: points.iter().any(|p| ecad_electrical::devices::commands::point_not_used::wired(doc, *p)),
            wire,
            goes_to,
        });
    }
    d.points.sort_by_cached_key(|p| ecad_electrical::references::devices::table::natural_key(&p.name));
    d
}

/// The wires on `points`, the sides of one point, by number, and the devices at their other ends. Where no tagged device is at
/// one, the others on their net.
fn goes(doc: &Document, points: &[ConnectionPointId], deps: &mut BTreeSet<ObjectRef>) -> (String, Vec<Neighbour>) {
    let (mut numbers, mut far): (Vec<String>, Vec<ConnectionPointId>) = (Vec::new(), Vec::new());
    for w in points.iter().flat_map(|t| doc.ends_at(*t)).map(|(w, _)| w) {
        deps.insert(ObjectRef::Wire(w));
        numbers.extend(ecad_model::connectivity::wiring::wire_number(doc, w));
        far.extend(doc.wires().get(&w).into_iter().flat_map(|x| x.ends));
    }
    let tagged = |t: &ConnectionPointId| {
        let c = doc.connection_points().get(t)?.device()?;
        Some((c, ecad_electrical::devices::tags::tag_of(doc, c)?.to_string()))
    };
    far.retain(|t| !points.contains(t));
    let none = !far.iter().any(|t| tagged(t).is_some());
    let conn = doc.connectivity();
    for (t, net) in points.iter().filter_map(|t| Some((*t, conn.net(conn.net_of_connection_point(*t)?)?))) {
        deps.extend(net.wires.iter().take(MAX_ROWS).map(|w| ObjectRef::Wire(*w)));
        if numbers.is_empty() {
            let seen = |part: &_| ecad_model::connectivity::wiring::number_seen(doc, part);
            numbers.extend(ecad_model::connectivity::earthing::of_part_at(doc, t, seen).flatten());
        }
        if none {
            far.extend(net.connection_points.iter().filter(|t| !points.contains(t)));
        }
    }
    let mut seen = BTreeSet::new();
    numbers.retain(|n| seen.insert(n.clone()));
    // Junctions and other untagged helpers are not named.
    let mut to: BTreeMap<(DeviceId, String), Vec<(ConnectionPointId, String)>> = BTreeMap::new();
    for t in far {
        let Some(c) = tagged(&t) else { continue };
        let name = ecad_electrical::devices::merge::label_of(doc, t);
        let points = to.entry(c).or_default();
        if !points.iter().any(|(_, n)| *n == name) {
            points.push((t, name));
        }
    }
    let mut rows = Vec::new();
    for ((c, tag), mut points) in to {
        deps.insert(ObjectRef::Device(c));
        points.sort_by_cached_key(|(_, n)| ecad_electrical::references::devices::table::natural_key(n));
        // The symbol that shows the point, else any of the device's.
        let reps: Vec<_> = doc.representations_of(ecad_model::Subject::Device(c)).collect();
        let shows = |r: &ecad_model::Representation, t| ecad_model::connectivity::derive::shown_by(doc, r).iter().any(|(x, _)| *x == t);
        let shown = points.first().and_then(|(t, _)| reps.iter().find(|(_, r)| shows(r, *t)));
        let rep = shown.or(reps.first()).map(|(id, _)| *id);
        let names: Vec<&str> = points.iter().map(|(_, n)| n.as_str()).collect();
        rows.push(Neighbour { words: format!("{tag}:{}", names.join(", ")), rep });
    }
    rows.sort_by_cached_key(|r| ecad_electrical::references::devices::table::natural_key(&r.words));
    (numbers.join(", "), rows)
}

/// The page a symbol is on (for the header of a page).
pub(crate) fn page_words(doc: &Document, page: PageId) -> (String, String) {
    let number = ecad_model::document::book::page_number(doc, page);
    let title = doc.pages().get(&page).map(|p| p.title.to_string()).unwrap_or_default();
    (number, title)
}
