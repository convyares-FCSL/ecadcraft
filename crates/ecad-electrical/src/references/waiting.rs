//! The reference ends that wait for their other end, of wires and of cables, and what they are found by.
//!
//! # Semantics
//! - A wire's arrow waits while it is linked with none and no other arrow has its name; a cable's end while it is linked to
//!   none. Worked out from the document at each call, never stored.
//! - One is found by any part of what it carries (a wire's number or potential, an arrow's name, a cable's tag), its
//!   description, its place or its page, in any case ([`Waiting::matches`]).

use std::collections::BTreeMap;

use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::{AidId, CableId, Document, PageId, Pt, RepresentationId, Subject};

use super::cables;
use crate::continuations;
use crate::error::CmdError;

/// What a reference end is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndOf {
    /// A wire: its arrow.
    Wire(AidId),
    /// A cable.
    Cable(CableId),
}

/// One end that waits.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub reference: RepresentationId,
    pub of: EndOf,
    /// What it is called: its name, else what its wire carries; its cable's tag. May be blank.
    pub name: String,
    /// What its wire carries, where that is not its name.
    pub carries: Option<String>,
    pub description: String,
    pub page: PageId,
    /// Its place as references give it (`2-C-4`).
    pub place: String,
    /// Its page (`page 2 "Field"`).
    pub page_words: String,
    pub direction: Option<ReferenceDirection>,
}

impl Waiting {
    /// Its words, on one line: name, description, place and page.
    pub fn words(&self) -> String {
        let parts = [self.name.as_str(), self.description.as_str(), self.place.as_str(), self.page_words.as_str()];
        parts.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("  ")
    }

    /// Whether `typed` is found in it; blank finds every one.
    pub fn matches(&self, typed: &str) -> bool {
        let typed = typed.trim().to_lowercase();
        typed.is_empty() || self.words().to_lowercase().contains(&typed) || self.carries.as_ref().is_some_and(|c| c.to_lowercase().contains(&typed))
    }

    /// Whether `typed` is exactly its name, what it carries, its description, its place, all its words or its ID.
    fn is(&self, typed: &str) -> bool {
        let said = [Some(self.name.as_str()), self.carries.as_deref(), Some(self.description.as_str()), Some(self.place.as_str())];
        let typed = typed.trim();
        said.into_iter().flatten().any(|s| !s.is_empty() && s.eq_ignore_ascii_case(typed))
            || self.words() == typed
            || RepresentationId::parse(typed) == Some(self.reference)
    }
}

/// Every end that waits, in page order, then by place.
pub fn all(doc: &Document) -> Vec<Waiting> {
    let mut places = super::devices::places::Places::new(doc);
    let arrows = doc.aids().keys().filter(|a| continuations::waits(doc, **a));
    let arrows = arrows.filter_map(|a| {
        let end = continuations::ends_joined(doc, &mut places, &continuations::joined(doc, *a)?).into_iter().next()?;
        let name = continuations::name_or_carried(doc, *a).unwrap_or_default();
        Some(Waiting {
            reference: end.rep,
            of: EndOf::Wire(*a),
            carries: continuations::carried(doc, *a).filter(|c| *c != name),
            name,
            description: continuations::description_of(doc, end.rep).unwrap_or_default().to_string(),
            page: end.page,
            place: end.text,
            page_words: cables::page_words(doc, end.page),
            direction: doc.aids().get(a).and_then(|x| x.continuation_direction()),
        })
    });
    let mut out: Vec<Waiting> = arrows.collect();
    out.extend(cables::all(doc).into_iter().filter(|r| r.orphan).map(|r| Waiting {
        reference: r.reference,
        of: EndOf::Cable(r.cable),
        name: crate::cables::cable_title(doc, r.cable),
        carries: None,
        description: continuations::description_of(doc, r.reference).unwrap_or_default().to_string(),
        page: r.page,
        place: r.locator(),
        page_words: cables::page_words(doc, r.page),
        direction: Some(r.direction),
    }));
    let order: BTreeMap<PageId, usize> = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect();
    out.sort_by_cached_key(|w| (order.get(&w.page).copied().unwrap_or(usize::MAX), w.place.clone(), w.reference));
    out
}

/// The one of `ends` that `typed` names: the only one it is exactly, else the only one it is found in.
///
/// # Errors
/// None, or several: in words that say so.
pub fn named<'a>(ends: &'a [Waiting], typed: &str) -> Result<&'a Waiting, CmdError> {
    let exact: Vec<&Waiting> = ends.iter().filter(|w| w.is(typed)).collect();
    let found = if exact.is_empty() { ends.iter().filter(|w| w.matches(typed)).collect() } else { exact };
    match found.as_slice() {
        [one] => Ok(one),
        [] => Err(CmdError::refused(format!("No waiting end is found by \"{}\": click the other end, or pick one that waits.", typed.trim()))),
        many => Err(CmdError::refused(format!("{} waiting ends are found by \"{}\": say its place as well, or pick one.", many.len(), typed.trim()))),
    }
}

/// The potential a wire's end placed at `at` on `page` carries: that of the loose line ending there.
pub fn potential_at(doc: &Document, page: PageId, at: Pt) -> Option<String> {
    let (route, _) = *crate::wires::routes::loose_ends_at(doc, page, at, crate::wires::ON_WIRE).first()?;
    potential_of_route(doc, route)
}

/// What a wire's end placed at `at` on `page` carries: the number of the loose line ending there, else its net's, else its
/// potential.
pub fn carried_at(doc: &Document, page: PageId, at: Pt) -> Option<String> {
    let (route, _) = *crate::wires::routes::loose_ends_at(doc, page, at, crate::wires::ON_WIRE).first()?;
    let wire = crate::wires::routes::wire_of_route(doc, route);
    let own = wire.and_then(|w| ecad_model::connectivity::wiring::own_number(doc, w)).map(str::to_string);
    let conn = doc.connectivity();
    let net = || ecad_model::connectivity::wiring::number_seen(doc, conn.net(conn.net_of_conductor(wire?)?)?);
    own.or_else(net).or_else(|| potential_of_route(doc, route))
}

/// The potential line `route` carries: its own, else its net's.
pub fn potential_of_route(doc: &Document, route: ecad_model::RouteId) -> Option<String> {
    let own = doc.routes().get(&route)?.potential.map(|p| doc.settings().wiring.potential_name(p));
    own.or_else(|| {
        let conn = doc.connectivity();
        let wire = crate::wires::routes::wire_of_route(doc, route)?;
        ecad_model::connectivity::wiring::net_potential(doc, conn.net(conn.net_of_conductor(wire)?)?).name
    })
}

/// The potential the arrow drawn as `reference` carries.
pub fn potential_of(doc: &Document, reference: RepresentationId) -> Option<String> {
    match doc.representations().get(&reference)?.subject {
        Subject::Aid(a) => continuations::potential_of(doc, a),
        _ => None,
    }
}

/// What to tell the person of joining ends that carry `one` and `other`: nothing unless both are known and differ.
pub fn differ(one: Option<&str>, other: Option<&str>) -> Option<String> {
    let (one, other) = (one?, other?);
    (!one.eq_ignore_ascii_case(other)).then(|| format!("One end carries {one} and the other {other}: joined, they are one net."))
}
