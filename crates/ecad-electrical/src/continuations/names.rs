//! What a continuation is called, and which arrows are joined by a link or a name.

use crate::references::devices::classify::Group;
use ecad_model::connectivity::continuation_key;
use ecad_model::{Aid, AidId, Document, Form, Representation, RepresentationId, Subject};

/// The name key of continuation `a` (`24V`), when it is a named continuation.
pub fn name_of(doc: &Document, a: AidId) -> Option<String> {
    continuation_key(doc.aids().get(&a)?)
}

/// The name of continuation `a` as typed, blank for none.
pub fn typed_name(doc: &Document, a: AidId) -> String {
    continuation(doc, a).and_then(|(n, _)| n).unwrap_or_default().to_string()
}

/// Its name, else what its wire carries ([`carried`]).
pub fn name_or_carried(doc: &Document, a: AidId) -> Option<String> {
    Some(typed_name(doc, a)).filter(|n| !n.trim().is_empty()).or_else(|| carried(doc, a))
}

/// What continuation `a` is called in a sentence or a list: its name, else what its wire carries, else what it is for.
pub fn display_name(doc: &Document, a: AidId) -> String {
    let words = || doc.representations_of(Subject::Aid(a)).find_map(|(r, _)| description_of(doc, r).map(str::to_string));
    name_or_carried(doc, a).or_else(words).unwrap_or_default()
}

/// What the wire on arrow `a` carries: its number, else its net's, else its potential's name.
pub fn carried(doc: &Document, a: AidId) -> Option<String> {
    use ecad_model::connectivity::wiring;
    let lines = || doc.connection_points_of(a).flat_map(|(t, _)| doc.routes_at(t));
    let of_wire = lines().filter_map(|r| crate::wires::routes::wire_of_route(doc, r)).find_map(|w| wiring::wire_number(doc, w));
    let conn = doc.connectivity();
    let net = || doc.connection_points_of(a).find_map(|(t, _)| conn.net(conn.net_of_connection_point(t)?));
    of_wire.or_else(|| wiring::number_seen(doc, net()?)).or_else(|| potential_of(doc, a))
}

/// The potential arrow `a` carries: that of the line on it, else its net's.
pub fn potential_of(doc: &Document, a: AidId) -> Option<String> {
    let conn = doc.connectivity();
    let own = doc.connection_points_of(a).flat_map(|(t, _)| doc.routes_at(t)).find_map(|r| doc.routes().get(&r)?.potential);
    own.map(|p| doc.settings().wiring.potential_name(p)).or_else(|| {
        let net = doc.connection_points_of(a).find_map(|(t, _)| conn.net(conn.net_of_connection_point(t)?))?;
        ecad_model::connectivity::wiring::net_potential(doc, net).name
    })
}

/// What a reference arrow's other ends are found by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Joined {
    /// The arrows of this name key that are linked with none.
    Name(String),
    /// This arrow and the one linked with it, if any.
    Arrow(AidId),
}

/// What joins continuation `a`: its link before its name.
pub fn joined(doc: &Document, a: AidId) -> Option<Joined> {
    let aid = doc.aids().get(&a).filter(|x| x.kind() == ecad_model::AidKind::Continuation)?;
    Some(match (doc.linked_arrow(a), continuation_key(aid)) {
        (Some(b), _) => Joined::Arrow(a.min(b)),
        (None, Some(name)) => Joined::Name(name),
        (None, None) => Joined::Arrow(a),
    })
}

/// The arrows `by` joins, in ID order.
pub(crate) fn arrows_joined(doc: &Document, by: &Joined) -> Vec<AidId> {
    match by {
        Joined::Name(key) => doc.continuations_named(key).into_iter().filter(|a| doc.linked_arrow(*a).is_none()).collect(),
        Joined::Arrow(a) => match joined(doc, *a) {
            Some(Joined::Arrow(_)) => {
                let mut both: Vec<AidId> = doc.linked_arrow(*a).into_iter().chain([*a]).collect();
                both.sort();
                both
            }
            Some(Joined::Name(_)) | None => Vec::new(),
        },
    }
}

/// The group of the arrows joined `by` in `doc`: keyed by their lowest aid ID.
pub fn group_key(doc: &Document, by: &Joined) -> Option<Group> {
    arrows_joined(doc, by).first().map(|c| Group::Continuation(*c))
}

/// The group of the arrows joined `by` and its members: every symbol representation of each, in
/// aid then representation order. O(arrows of the name).
pub(crate) fn group_joined(doc: &Document, by: &Joined) -> Option<(Group, Vec<RepresentationId>)> {
    let ids = arrows_joined(doc, by);
    let g = Group::Continuation(*ids.first()?);
    let members: Vec<RepresentationId> =
        ids.iter().flat_map(|a| doc.representations_of(Subject::Aid(*a))).filter(|(_, r)| r.form == Form::Symbol).map(|(id, _)| id).collect();
    (!members.is_empty()).then_some((g, members))
}

/// The group a representation is a member of, when it is a continuation arrow's symbol.
pub(crate) fn group_of_rep(doc: &Document, r: &Representation) -> Option<Group> {
    let Subject::Aid(a) = r.subject else { return None };
    if r.form != Form::Symbol {
        return None;
    }
    group_key(doc, &joined(doc, a)?)
}

/// The description of drawn arrow `rep`: what it is for (`TO PSU`).
pub fn description_of(doc: &Document, rep: RepresentationId) -> Option<&str> {
    doc.representations().get(&rep)?.description.as_ref().map(|d| d.as_str())
}

/// Continuation `a`'s name and caption, when `a` is a continuation.
pub fn continuation(doc: &Document, a: AidId) -> Option<(Option<&str>, Option<&str>)> {
    match doc.aids().get(&a)? {
        Aid::Continuation { name, caption, .. } => Some((name.as_ref().map(|n| n.as_str()), caption.as_ref().map(|c| c.as_str()))),
        Aid::Box(_) | Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_) | Aid::SingleLine(_) => None,
    }
}
