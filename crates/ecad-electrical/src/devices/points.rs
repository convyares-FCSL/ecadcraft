//! The connection points of a device: what each is called, which of them a symbol shows, and which are one point.

use super::*;

/// The connection points of device `c` that representation `r` shows, each with where it sits: in the definition's local frame
/// for a symbol, on the page for a drawn representation; in definition order for a symbol.
pub fn shown_connection_points(doc: &Document, c: DeviceId, r: &Representation) -> Vec<(ConnectionPointId, Pt)> {
    match &r.form {
        Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. } => r.connection_points.iter().map(|(t, p)| (*t, *p)).collect(),
        Form::Symbol => {
            let Some((def, _)) = rep_definition(doc, r).filter(|_| r.subject == Subject::Device(c)) else { return Vec::new() };
            let mut v = doc.points_of_symbol(r);
            let order = |p: &Pt| def.connection_points.iter().position(|td| td.at.near(*p, 1e-9)).unwrap_or(usize::MAX);
            v.sort_by_key(|(t, p)| (order(p), *t));
            v
        }
        // A footprint shows no connection points.
        Form::Footprint(_) => Vec::new(),
    }
}

/// A terminal's name: its label, else its definition key; its ID only when it has neither. A
/// point drawn with an empty label (a project symbol's earth point) is named by its key, never by
/// its 32-digit ID (pack re-run, bug 1).
pub fn label_of(doc: &Document, t: ConnectionPointId) -> String {
    let term = doc.connection_points().get(&t);
    term.and_then(|x| x.label.as_ref().map(ToString::to_string))
        .or_else(|| term.and_then(|x| x.key.as_ref()).map(ToString::to_string))
        .unwrap_or_else(|| t.hex())
}

/// The terminal labels of component `c`.
pub fn labels_of(doc: &Document, c: DeviceId) -> BTreeSet<String> {
    doc.connection_points_of(c).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect()
}

/// Whether point `x` of a sensor or a PLC slot is its + or -, and no channel's.
pub(crate) fn supplied_at(x: &ecad_model::ConnectionPoint) -> bool {
    x.polarity.is_some() && x.key.as_ref().is_none_or(|k| k.role().is_none())
}

/// Connection point `t` and, for a terminal's side, its other sides: one point electrically.
pub(crate) fn one_point(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let Some(term) = doc.connection_points().get(&t) else { return vec![t] };
    if !term.key.as_ref().is_some_and(|k| k.edge().is_some()) {
        return vec![t];
    }
    let mut out = vec![t];
    out.extend(
        doc.connection_points_of(term.owner)
            .filter(|(id, x)| *id != t && x.label == term.label && x.key.as_ref().is_some_and(|k| k.edge().is_some()))
            .map(|(id, _)| id),
    );
    out
}

/// Whether a line ends on point `t` itself.
pub fn wired(doc: &Document, t: ConnectionPointId) -> bool {
    doc.has_ends(t) || doc.routes_at(t).next().is_some()
}

/// Whether nothing is on point `t`, and it is the one side that speaks for the point: a terminal shows one point on
/// several sides, which is wired when any side has a line, and whose first side (N, E, S, W) stands for it.
pub fn stands_open(doc: &Document, t: ConnectionPointId) -> bool {
    let Some(x) = doc.connection_points().get(&t) else { return false };
    if wired(doc, t) {
        return false;
    }
    let Some(side) = x.key.as_ref().and_then(|k| k.edge()) else { return true };
    !doc.connection_points_of(x.owner)
        .filter(|(id, o)| *id != t && o.label == x.label)
        .filter_map(|(id, o)| o.key.as_ref().and_then(|k| k.edge()).map(|c| (id, c)))
        .any(|(id, c)| c < side || wired(doc, id))
}
