//! The list of connector pins ([`ecad_model::objects::report::CONNECTOR_PLAN`]): for each pin of a connector that mates, what
//! lands on its socket and what lands on its plug.
//!
//! # Semantics
//! - A row is a pin position, by the connector's tag and the pin's name (`-X10:1`), with both halves in it. Every pin the connector
//!   has is there, drawn or not: one with nothing on it is blank on that side.
//! - Several wires on one side of a pin are in one cell of each column, in the same order, a dash where one of them has no value.
//! - A line drawn from the pin that carries no wire says where it goes: the continuation it ends at (`24V >`), else that it is a
//!   loose end. So a pin that reads blank is one with nothing drawn on it.
//! - The connectors are in tag order, each one's pins in the connector's own order.
//! - In a place, it has the connectors with either half there, each with both halves.

use std::borrow::Cow;

use ecad_model::naming::order::natural_cmp;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::report::{ConnectorColumn, WireColumn};
use ecad_model::{ConnectionPointId, DeviceId, Document, End, PageId, Pt, Word};

use super::kept::{Judge, ListRows, Read, RowsOf, wire_cell};
use super::{Cell, ReportColumn};
use crate::checks::Sentence;
use crate::defaults::bom::place;
use crate::symbols::Side;
use crate::terminal_strips::strip_model::{ends_open, open_continuations, potential_at};

/// One pin of a connector.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectorPin {
    pub device: DeviceId,
    /// The connector's tag, and the pin's full name (`-X10:1`).
    pub connector: String,
    pub pin: String,
    /// What the pin carries, when somebody said.
    pub description: String,
    /// What it is drawn as on the socket and on the plug; none on a half where it is not drawn.
    pub points: [Vec<ConnectionPointId>; 2],
    /// Each half's location.
    pub locations: [Option<String>; 2],
    /// Where it is drawn, its socket first.
    pub go: Option<(PageId, Pt)>,
}

/// The connectors of `doc` with a socket and a plug.
pub fn connectors(doc: &Document) -> impl Iterator<Item = DeviceId> + '_ {
    doc.devices().keys().copied().filter(|c| crate::connectors::connector_of(doc, *c).is_some_and(|x| x.mating))
}

/// Every pin of every connector of `doc` that mates.
pub fn pins(doc: &Document) -> Vec<ConnectorPin> {
    let mut connectors: Vec<(String, DeviceId)> = connectors(doc).map(|c| (crate::devices::tags::tag_words(doc, c), c)).collect();
    connectors.sort_by(|a, b| natural_cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
    let mut out = Vec::new();
    for (tag, c) in connectors {
        let drawn = crate::connectors::drawn(doc, c);
        let locations = [Side::Socket, Side::Plug].map(|side| crate::locations::half_location(doc, c, side).value);
        for name in crate::connectors::pins_of(doc, c, &drawn) {
            let points = [&drawn.socket, &drawn.plug].map(|half| half.get(&name).cloned().unwrap_or_default());
            let go = drawings(doc, &points).next();
            let description = crate::connectors::connector_of(doc, c).and_then(|x| x.pin_description(&name)).unwrap_or_default().to_string();
            let pin = format!("{tag}:{name}");
            out.push(ConnectorPin { device: c, connector: tag.clone(), pin, description, points, locations: locations.clone(), go });
        }
    }
    out
}

/// Which half a column is of, and the wire list's column it shows of the wires there; `None` in the second: the far end.
fn of_half(c: ConnectorColumn) -> Option<(usize, Option<WireColumn>)> {
    use ConnectorColumn as C;
    Some(match c {
        C::SocketFrom => (0, None),
        C::SocketWireNumber => (0, Some(WireColumn::WireNumber)),
        C::SocketSize => (0, Some(WireColumn::CrossSection)),
        C::SocketColour => (0, Some(WireColumn::Colour)),
        C::SocketCable => (0, Some(WireColumn::Cable)),
        C::SocketCore => (0, Some(WireColumn::Core)),
        C::PlugTo => (1, None),
        C::PlugWireNumber => (1, Some(WireColumn::WireNumber)),
        C::PlugSize => (1, Some(WireColumn::CrossSection)),
        C::PlugColour => (1, Some(WireColumn::Colour)),
        C::PlugCable => (1, Some(WireColumn::Cable)),
        C::PlugCore => (1, Some(WireColumn::Core)),
        C::Connector | C::Pin | C::PinDescription | C::SocketLocation | C::PlugLocation | C::Potential | C::Page => return None,
        C::User1 | C::User2 | C::User3 | C::User4 | C::User5 => return None,
    })
}

/// What column `c` of the wire list shows (`None`: the far end) of the wires on `points`.
fn landing(x: &Read<'_>, points: &[ConnectionPointId], c: Option<WireColumn>) -> Cell {
    let mut cells: Vec<Cell> = Vec::new();
    for t in points {
        for (w, end) in x.doc.ends_at(*t) {
            let Some(r) = x.m.wire(w) else { continue };
            // The row has its ends in the wire list's order.
            let far = if (end == End::A) == r.ends_swapped { WireColumn::From } else { WireColumn::To };
            let cell = wire_cell(c.unwrap_or(far), x.m, r);
            cells.push(if cell.flag.is_some() { Cell::default() } else { cell });
        }
    }
    if c.is_none() {
        cells.extend(points.iter().flat_map(|t| open_continuations(x.doc, *t)).map(|name| Cell::ok(format!("{name} >"))));
        if cells.is_empty() && ends_open(x.doc, points) {
            return Cell::said(Sentence::new("loose end"));
        }
    }
    // One cable or size for all of them is said once for each, so the first wire is the first in every column.
    Cell::joined(cells)
}

/// Each drawing of `points`: its page and where on it.
fn drawings<'a>(doc: &'a Document, points: &'a [Vec<ConnectionPointId>; 2]) -> impl Iterator<Item = (PageId, Pt)> + 'a {
    let shown = points.iter().flatten().flat_map(|t| doc.representations_showing(*t));
    shown.filter_map(|(_, r)| Some((r.page, crate::references::devices::classify::anchor(doc, r)?)))
}

/// The places `points` are drawn at, each once.
fn drawn_at(doc: &Document, points: &[Vec<ConnectionPointId>; 2]) -> String {
    let mut out: Vec<String> = Vec::new();
    for (page, at) in drawings(doc, points) {
        let at = ecad_model::connectivity::wiring::place(doc, page, at);
        if let Some(at) = at.map(|p| p.text(doc.settings().reference_style())).filter(|at| !out.contains(at)) {
            out.push(at);
        }
    }
    out.join(", ")
}

impl ReportColumn for ConnectorColumn {
    fn header(self) -> &'static str {
        ConnectorColumn::header(self)
    }
    fn field(self) -> Option<FieldId> {
        if self == ConnectorColumn::Potential { Some(FieldId::WirePotential) } else { self.user_field() }
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
    fn unit(self) -> Option<&'static str> {
        matches!(self, ConnectorColumn::SocketSize | ConnectorColumn::PlugSize).then_some("mm\u{b2}")
    }
}

impl ListRows for ConnectorColumn {
    type Row<'a> = ConnectorPin;
    const COUNT: [&'static str; 2] = ["{n} pins", "{n} of {total} pins"];
    const NONE: [&'static str; 2] = ["No connectors yet.", "No pins to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<ConnectorPin>, usize) {
        let mut all = pins(x.doc);
        let total = all.len();
        all.retain(|r| judge.is_all() || r.locations.iter().flatten().any(|l| judge.location_once(l)));
        (all, total)
    }

    fn cell(self, x: &Read<'_>, r: &ConnectorPin) -> Cell {
        if let Some((half, c)) = of_half(self) {
            return landing(x, &r.points[half], c);
        }
        if let Some(f) = self.user_field() {
            return x.doc.devices().get(&r.device).map(|d| super::kept::user_cell(Some(f), &d.user)).unwrap_or_default();
        }
        let location = |i: usize| r.locations[i].as_deref().map(|l| place(x.level, l).to_string()).unwrap_or_default();
        Cell::ok(match self {
            ConnectorColumn::Connector => r.connector.clone(),
            ConnectorColumn::Pin => r.pin.clone(),
            ConnectorColumn::PinDescription => r.description.clone(),
            ConnectorColumn::SocketLocation => location(0),
            ConnectorColumn::PlugLocation => location(1),
            ConnectorColumn::Potential => r.points.iter().flatten().find_map(|t| potential_at(x.doc, *t)).unwrap_or_default(),
            ConnectorColumn::Page => drawn_at(x.doc, &r.points),
            _ => String::new(),
        })
    }

    fn rows_of(columns: Vec<Self>, rows: Vec<ConnectorPin>) -> RowsOf {
        RowsOf::ConnectorPins(columns, rows)
    }

    /// Those of the ready-made plan fill the page, the same on each side of the pin.
    fn width(self) -> Option<f64> {
        use ConnectorColumn as C;
        Some(match self {
            C::Connector => 30.0,
            C::Pin => 34.0,
            C::PinDescription => 30.0,
            C::SocketFrom | C::PlugTo => 43.0,
            C::SocketWireNumber | C::PlugWireNumber => 26.0,
            C::SocketSize | C::PlugSize => 22.0,
            C::SocketColour | C::PlugColour => 26.0,
            C::SocketCable | C::PlugCable => 26.0,
            C::SocketCore | C::PlugCore => 20.0,
            C::SocketLocation | C::PlugLocation => 30.0,
            C::Potential => 24.0,
            C::Page => 26.0,
            C::User1 | C::User2 | C::User3 | C::User4 | C::User5 => super::kept::USER_W,
        })
    }
}
