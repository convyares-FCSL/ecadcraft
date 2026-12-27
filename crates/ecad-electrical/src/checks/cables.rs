//! The cable checks: references, cores and the stale cores of a wire.

use super::places::*;
use super::*;

/// The checks of cable `k`'s reference ends: one row for each with no other end (`/?`).
/// Reads that cable's cores and representations only.
pub fn reference_checks(doc: &Document, k: CableId) -> Vec<Check> {
    let orphans = ecad_model::connectivity::derive::orphan_references_of(doc, k);
    let place = |rid: ecad_model::RepresentationId| {
        let r = doc.representations().get(&rid)?;
        let at = r.items.first().and_then(|i| doc.items().get(i)).and_then(|i| match &i.kind {
            ecad_model::ItemKind::Primitive(ecad_model::Primitive::Point { at }) if at.is_finite() => Some(*at),
            _ => None,
        });
        let said = Sentence::subject(Fill::own(format!("{} /?", crate::cables::cable_title(doc, k))));
        Some(Check { kind: Kind::OrphanReference, page: Some(r.page), at, object: Object::Reference(rid), said, fix: None })
    };
    orphans.into_iter().filter_map(place).collect()
}

/// The checks of cable `k`: a provisional tag; a tag another cable or a device holds.
pub fn cable_checks(doc: &Document, k: ecad_model::CableId) -> Vec<Check> {
    cable_checks_in(&mut Places::new(doc), &wires::routes::LineWires::new(doc), k)
}

/// As [`cable_checks`], reading the book and grids through `places` and the wires of lines through `of`.
pub(crate) fn cable_checks_in(places: &mut Places<'_>, of: &wires::routes::LineWires<'_>, k: ecad_model::CableId) -> Vec<Check> {
    let doc = places.doc();
    let mut out = Vec::new();
    // A cable not drawn yet has one Note row and no core rows; its
    // planned ends and glands are not checked until it is drawn.
    let drawn = crate::cables::is_drawn(doc, k);
    // One that joins two network ports is on the network page.
    let on_network = |c: &ecad_model::Cable| c.ends.from.port.is_some() && c.ends.to.port.is_some();
    if !drawn && doc.cables().get(&k).is_some_and(|c| !on_network(c)) {
        let name = crate::cables::cable_title(doc, k);
        out.push(Check {
            kind: Kind::CableNotDrawn,
            page: None,
            at: None,
            object: Object::Cable(k),
            said: Sentence::subject(Fill::own(name)),
            fix: Some(Fix::AssignCable(k)),
        });
    }
    crate::devices::network::cable_checks(places, k, &mut out);
    out.extend(crate::cables::value_checks(doc, k, drawn));
    core_place_checks(doc, of, k, &mut out);
    slash_checks(doc, k, &mut out);
    // Every core is connected at both ends or marked spare.
    let open = if drawn { crate::styles::cable::open_cores(doc, k) } else { Vec::new() };
    if !open.is_empty() {
        let (page, at) = ecad_model::naming::numbering::rep_anchor(doc, Subject::Cable(k)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
        let name = crate::cables::cable_title(doc, k);
        for (i, o) in open.into_iter().enumerate() {
            // An unwired core is "not assigned": the row names the cable and the core.
            let said = Sentence::subject(Fill::own(format!("{name} {}", o.label))).also(o.label.clone()).also(i);
            out.push(Check {
                kind: Kind::CoreOpen,
                page,
                at,
                object: Object::Cable(k),
                said,
                fix: Some(Fix::CoreOpen(k, u16::try_from(i).unwrap_or(u16::MAX))),
            });
        }
    }
    let Some(cable) = doc.cables().get(&k) else { return out };
    let (Some(key), Some(t)) = (cable.tag_key(), cable.tag_shown()) else { return out };
    if !cable.is_provisional() && doc.cables_with(&key).len() < 2 && doc.components_with(&key).is_empty() {
        return out;
    }
    let (page, at) = ecad_model::naming::numbering::rep_anchor_in(places, Subject::Cable(k)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
    if cable.is_provisional() {
        out.push(Check {
            kind: Kind::ProvisionalTag,
            page,
            at,
            object: Object::Cable(k),
            said: Sentence::subject(Fill::own(t.clone())),
            fix: Some(Fix::Finalise),
        });
    }
    if doc.cables_with(&key).len() > 1 {
        out.push(Check {
            kind: Kind::DuplicateTag,
            page,
            at,
            object: Object::Cable(k),
            said: Sentence::new("Two cables share {tag}").with("tag", Fill::own(t.clone())),
            fix: None,
        });
    } else if !doc.components_with(&key).is_empty() {
        out.push(Check {
            kind: Kind::DuplicateTag,
            page,
            at,
            object: Object::Cable(k),
            said: Sentence::new("A cable and a device share {tag}").with("tag", Fill::own(t.clone())),
            fix: None,
        });
    }
    out
}

/// How near a slash must pass a line to meet it, in drawing units.
const ON_LINE: f64 = 1e-6;

/// A row for each slash of cable `k` that does not meet a line of a core it shows, at the slash; none for a cable drawn
/// as text, which draws no slash.
fn slash_checks(doc: &Document, k: ecad_model::CableId, out: &mut Vec<Check>) {
    let Some(cable) = doc.cables().get(&k) else { return };
    if crate::defaults::wires::cable_form(doc, k) == ecad_model::CableForm::Text {
        return;
    }
    for (id, r) in doc.representations_of(Subject::Cable(k)) {
        let missed = crate::cables::slash::missed(doc, id, r, ON_LINE);
        let named =
            |(i, m): (usize, &ecad_model::Core)| missed.contains(&m.id).then(|| m.label_str().map_or_else(|| (i + 1).to_string(), str::to_string));
        let cores: Vec<String> = cable.cores.iter().enumerate().filter_map(named).collect();
        if cores.is_empty() {
            continue;
        }
        let at = r.items.first().and_then(|i| doc.items().get(i)).and_then(|i| match &i.kind {
            ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a, .. }) => Some(*a),
            _ => None,
        });
        let said = Sentence::new("{name} core {core}: its slash does not meet the wire. Move one back, or erase the slash and draw it again.")
            .with("name", Fill::own(crate::cables::cable_title(doc, k)))
            .with("core", crate::cables::slash::name_list(&cores));
        out.push(Check { kind: Kind::SlashMissesCore, page: Some(r.page), at, object: Object::Cable(k), said, fix: None });
    }
}

/// The rows of cable `k`'s cores on lines: a core whose line has one end
/// landed, and a core whose stored place is not the one its line now gives
/// ([`ecad_model::connectivity::wire_order::core_position`]). Reads only the cable's own cores and their lines.
pub(super) fn core_place_checks(doc: &Document, of: &wires::routes::LineWires<'_>, k: ecad_model::CableId, out: &mut Vec<Check>) {
    let Some(cable) = doc.cables().get(&k) else { return };
    let name = crate::cables::cable_title(doc, k);
    for (i, m) in cable.cores.iter().enumerate() {
        let core = m.label_str().map(str::to_string).unwrap_or_else(|| (i + 1).to_string());
        if let ecad_model::CorePosition::Wire(w) = m.position {
            if let Some(now) = wire_core_stale(doc, of, w) {
                let (page, at) = if doc.wires().contains_key(&w) { conductor_place(doc, w, None) } else { (None, None) };
                let said = Sentence::new("{name} core {core}: stored on a wire, but {now}.")
                    .with("name", Fill::own(name.clone()))
                    .with("core", core.clone())
                    .with("now", Fill::Word(now));
                out.push(Check { kind: Kind::CorePlaceStale, page, at, object: Object::Cable(k), said, fix: None });
            }
            continue;
        }
        let ecad_model::CorePosition::Route { route, landed } = m.position else { continue };
        let (page, at) = route_place(doc, route, None);
        let found = ecad_model::connectivity::wire_order::core_position(doc, route);
        if found != m.position {
            let said = match found {
                ecad_model::CorePosition::Route { landed: Some(t), .. } => {
                    Sentence::new("{name} core {core}: stored on a line, but its line is landed at {point}.")
                        .with("point", Fill::name(About::ConnectionPoint(t), wires::words::point_words(doc, t)))
                }
                ecad_model::CorePosition::Wire(_) => Sentence::new("{name} core {core}: stored on a line, but its line now carries a wire."),
                ecad_model::CorePosition::Route { landed: None, .. } => {
                    Sentence::new("{name} core {core}: stored on a line, but its line has no end landed.")
                }
                ecad_model::CorePosition::Unplaced => Sentence::new("{name} core {core}: stored on a line, but its line is gone."),
            }
            .with("name", Fill::own(name.clone()))
            .with("core", core.clone());
            out.push(Check { kind: Kind::CorePlaceStale, page, at, object: Object::Cable(k), said, fix: None });
        } else if let Some(t) = landed {
            let said = Sentence::new("{name} core {core} is landed at {point} only.")
                .with("name", Fill::own(name.clone()))
                .with("core", core.clone())
                .with("point", Fill::name(About::ConnectionPoint(t), wires::words::point_words(doc, t)));
            out.push(Check { kind: Kind::CoreOneEnd, page, at, object: Object::Cable(k), said, fix: None });
        }
    }
}

/// Why a core stored on wire `w` is stale, in words: the wire is gone, or lines land at its ends
/// but none of them carries it. `None` when it holds (a wire with no line at its ends, made by a
/// command that draws none, is not judged).
pub(super) fn wire_core_stale(doc: &Document, of: &wires::routes::LineWires<'_>, w: WireId) -> Option<&'static str> {
    let Some(wire) = doc.wires().get(&w) else { return Some("its wire is gone") };
    let mut lines = wire.ends.iter().flat_map(|t| doc.routes_at(*t)).peekable();
    lines.peek()?;
    let carried = lines.any(|r| ecad_model::connectivity::wire_order::wire_of_route(doc, r) == Some(w) || of.drawn(r).contains(&w));
    (!carried).then_some("no line carries that wire now")
}

/// The connection points `route` lands on, and those of each route it ends on (a T, one level).
pub(crate) fn route_points(doc: &Document, route: &ecad_model::Route) -> Vec<ConnectionPointId> {
    let mut out: Vec<ConnectionPointId> = route.points_landed().collect();
    for on in route.ends.iter().filter_map(|e| e.route()) {
        if let Some(r) = doc.routes().get(&on) {
            out.extend(r.points_landed());
        }
    }
    out
}
