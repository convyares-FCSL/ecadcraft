//! The cable cores the wire list has no line for ([`one_short`]).
//!
//! # Semantics
//! - One row for each core or line a net has no wire for, with the points it runs between, named in tag order.
//! - It is worked out with the rows of its net, so it follows every line, wire and core on the net.
//! - A line drawn past the points of several cables, where the drawing does not say which two are meant, is named without them.

use ecad_model::connectivity::NetData;
use ecad_model::connectivity::one_short::{Short, one_short};
use ecad_model::connectivity::wire_order::{led_by_others, wire_of_route};
use ecad_model::{Cable, CableId, ConnectionPointId, Core, CoreId, CorePosition, Document, Node, RouteId, WireId};

use super::places::{conductor_place, route_place};
use super::{About, Check, Fill, Kind, Object, Sentence};
use crate::wires::words::point_words;

/// The rows of `net`.
pub(super) fn rows(doc: &Document, net: &NetData) -> Vec<Check> {
    one_short(doc, net).into_iter().map(|s| row(doc, s)).collect()
}

/// What a change of a cable's tag or cores from `before` to `after` may give or take a row: the lines and wires they are on.
pub(super) fn touched<'a>(before: Option<&'a Cable>, after: Option<&'a Cable>) -> impl Iterator<Item = Node> + 'a {
    let same = before.zip(after).is_some_and(|(b, a)| b.cores == a.cores && b.tag == a.tag);
    let cores = before.into_iter().chain(after).filter(move |_| !same).flat_map(|c| &c.cores);
    cores.filter_map(|m| match m.position {
        CorePosition::Wire(w) => Some(Node::Wire(w)),
        CorePosition::Route { route, .. } => Some(Node::Route(route)),
        CorePosition::Unplaced => None,
    })
}

/// The wires whose rows go by line `r`, one of a cable's: those of its other cores with a choice of ends.
pub(super) fn led_by(doc: &Document, r: RouteId) -> impl Iterator<Item = Node> + '_ {
    let cables = wire_of_route(doc, r).map(|w| doc.cables_of(w)).unwrap_or_default();
    cables.into_iter().flat_map(|k| led_by_others(doc, k)).map(Node::Wire)
}

fn row(doc: &Document, s: Short) -> Check {
    let (object, (page, at), said) = match s {
        Short::Line { cable, core, route, ends } => {
            let said = match ends {
                Some(ends) => {
                    let said = "{name} core {core}, from {from} to {to}, is not in the wire list: other wires join these two points already.";
                    between(doc, Sentence::new(said), ends)
                }
                None => Sentence::new("{name} core {core} is not in the wire list: other wires join the points its line leads to already."),
            };
            (Object::Cable(cable), route_place(doc, route, None), of_core(doc, said, cable, core))
        }
        Short::Listed { cable, core, wire, ends } => {
            let said = Sentence::new(
                "{name} core {core}, from {from} to {to}, is not in the wire list, which has it as {listed}: other wires join these two points already.",
            );
            let said = between(doc, said, ends).with("listed", Fill::own(ends_words(doc, wire)));
            (Object::Cable(cable), conductor_place(doc, wire, None), of_core(doc, said, cable, core))
        }
        Short::Second { route, wire, ends } => {
            let said = between(doc, Sentence::new("The second line from {from} to {to} is not in the wire list: the one listed is {core}."), ends);
            let said = said.with("core", Fill::own(wire_core(doc, wire)));
            (Object::Route(route), route_place(doc, route, None), said)
        }
    };
    Check { kind: Kind::WireListShort, page, at, object, said, fix: None }
}

/// The core wire `w` is, in words: `-W01 1`.
fn wire_core(doc: &Document, w: WireId) -> String {
    let core = |k: CableId| Some(format!("{} {}", crate::cables::cable_title(doc, k), label(doc, k, |m| m.wire() == Some(w))));
    doc.cables_of(w).first().copied().and_then(core).unwrap_or_default()
}

/// The label of the first core of `cable` that `is` it, else its place.
fn label(doc: &Document, cable: CableId, is: impl Fn(&Core) -> bool) -> String {
    let cores = doc.cables().get(&cable).map(|c| c.cores.as_slice()).unwrap_or_default();
    let found = cores.iter().enumerate().find(|(_, m)| is(m));
    found.map_or_else(|| "?".to_string(), |(i, m)| m.label_str().map_or_else(|| (i + 1).to_string(), str::to_string))
}

fn of_core(doc: &Document, said: Sentence, cable: CableId, core: CoreId) -> Sentence {
    said.with("name", Fill::own(crate::cables::cable_title(doc, cable))).with("core", label(doc, cable, |m| m.id == core))
}

fn between(doc: &Document, said: Sentence, ends: [ConnectionPointId; 2]) -> Sentence {
    let mut ends = ends.map(|t| (point_words(doc, t), t));
    ends.sort_by(|a, b| crate::locations::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
    let [from, to] = ends.map(|(words, t)| Fill::name(About::ConnectionPoint(t), words));
    said.with("from", from).with("to", to)
}

/// The two ends of wire `w` in words: `-X1:1 – -X2:1`.
fn ends_words(doc: &Document, w: WireId) -> String {
    let Some(wire) = doc.wires().get(&w) else { return "?".into() };
    let mut ends = wire.ends.map(|t| point_words(doc, t));
    ends.sort_by(|a, b| crate::locations::natural_cmp(a, b));
    ends.join(" \u{2013} ")
}
