//! What works a contact: a device with contacts and nothing that works them, and a coil drawn twice under one tag.
//!
//! # Semantics
//! - **Nothing works it** ([`nothing_works_it`]): a relay, contactor or solid-state relay with a contact drawn and no
//!   symbol that could be its coil or input, on any page. A device worked by hand, a protective device (a breaker, a motor
//!   breaker, an overload) and a sensor work their own contacts. A sub-part is worked by the device it belongs to, and an
//!   auxiliary block by the device it is linked to.
//! - **A second coil** ([`second_coil`]): a coil drawn again as an additional main symbol, showing points its device has.
//!   A coil with points of its own is another coil of the device, as of a reversing pair. So are the set and the reset coil of a
//!   latching relay, also when they share a point.

use ecad_model::objects::devices::Operator;
use ecad_model::objects::user::LinkKind;
use ecad_model::{DeviceType, Form, PartRole, Representation};

use super::*;
use crate::devices::latching::are_a_pair;
use crate::references::devices::classify::anchor;
use crate::symbols::reps::in_book_order_in;

/// What device `c`'s contacts are worked by: `None` when it is no relay, contactor or solid-state relay.
fn operator(doc: &Document, c: DeviceId) -> Option<&Operator> {
    match &doc.devices().get(&c)?.device_type {
        DeviceType::Switching(s) if s.operator != Operator::Manual => Some(&s.operator),
        _ => None,
    }
}

/// Whether device `c` is drawn by more than its contacts, on any page.
fn has_body(doc: &Document, c: DeviceId) -> bool {
    doc.representations_of(Subject::Device(c)).any(|(_, r)| matches!(r.role.part(), Some(PartRole::Head | PartRole::Additional | PartRole::Other)))
}

/// The row of device `c`, whose contacts nothing drawn works, at the first of them.
pub(super) fn nothing_works_it(places: &mut Places<'_>, c: DeviceId) -> Option<Check> {
    let doc = places.doc();
    let coil = matches!(operator(doc, c)?, Operator::Coil(_));
    let contact = |r: &Representation| r.form == Form::Symbol && r.role.part() == Some(PartRole::Contact);
    let contacts: Vec<_> =
        doc.representations_of(Subject::Device(c)).filter(|(_, r)| contact(r) && ecad_model::document::sheet::page_checks(doc, r.page)).collect();
    if contacts.is_empty() {
        return None;
    }
    let linked = doc.links_of(c).filter(|(_, l)| l.kind == LinkKind::AuxiliaryBlock).map(|(_, l)| l.other(c));
    if std::iter::once(c).chain(doc.belongs_to(c)).chain(linked).any(|d| has_body(doc, d)) {
        return None;
    }
    let first = doc.representations().get(in_book_order_in(places, contacts).first()?)?;
    let said = match coil {
        true => Sentence::new("{who} has contacts but no coil: nothing drawn works them"),
        false => Sentence::new("{who} has contacts but no input: nothing drawn works them"),
    };
    Some(Check {
        kind: Kind::NothingWorksIt,
        page: Some(first.page),
        at: anchor(doc, first),
        object: Object::Device(c),
        said: said.with("who", Fill::own(crate::devices::tags::tag_words(doc, c))),
        fix: None,
    })
}

/// Whether symbol `d` is a coil: a main symbol that makes a relay or contactor.
fn is_coil(d: &ecad_model::Definition) -> bool {
    d.part_role == PartRole::Head && matches!(&d.device_type, DeviceType::Switching(s) if matches!(s.operator, Operator::Coil(_)))
}

/// Where the coil of device `c` is drawn, when symbol `d` is a coil too and `c` has its main symbol already: placing `d` with its
/// tag draws a second one. `None` for the coil that resets a latching relay beside the one that sets it, and the other way round.
pub fn drawn_already(doc: &Document, c: DeviceId, d: &ecad_model::Definition) -> Option<String> {
    crate::symbols::reps::head(doc, c).filter(|_| is_coil(d))?;
    let again = |id: &ecad_model::RepresentationId| !definition(doc, id).is_some_and(|has| are_a_pair(has, d));
    let first = doc.representations().get(coils(&mut Places::new(doc), c).iter().find(|id| again(id))?)?;
    Some(crate::references::devices::places::Places::new(doc).text(first.page, anchor(doc, first)))
}

fn drawn<'a>(doc: &'a Document, id: &ecad_model::RepresentationId) -> Option<&'a Representation> {
    doc.representations().get(id)
}

fn definition<'a>(doc: &'a Document, id: &ecad_model::RepresentationId) -> Option<&'a ecad_model::Definition> {
    crate::devices::tags::rep_definition(doc, drawn(doc, id)?).map(|(d, _)| d)
}

/// The coils drawn of device `c`, in book order.
fn coils(places: &mut Places<'_>, c: DeviceId) -> Vec<ecad_model::RepresentationId> {
    let doc = places.doc();
    let drawn = doc.representations_of(Subject::Device(c)).filter(|(_, r)| {
        let main = matches!(r.role.part(), Some(PartRole::Head | PartRole::Additional));
        main && crate::devices::tags::rep_definition(doc, r).is_some_and(|(d, _)| is_coil(d))
    });
    let drawn = drawn.collect();
    in_book_order_in(places, drawn)
}

/// The row of device `c` when a coil drawn as an additional main symbol shows points another of its coils shows, at the
/// first such coil.
pub(super) fn second_coil(places: &mut Places<'_>, c: DeviceId) -> Option<Check> {
    let doc = places.doc();
    let all = coils(places, c);
    if all.len() < 2 {
        return None;
    }
    let points = |id: &ecad_model::RepresentationId| -> BTreeSet<ConnectionPointId> {
        drawn(doc, id).into_iter().flat_map(|r| crate::devices::merge::shown_connection_points(doc, c, r)).map(|(t, _)| t).collect()
    };
    let pair = |a: &ecad_model::RepresentationId, b: &ecad_model::RepresentationId| {
        definition(doc, a).zip(definition(doc, b)).is_some_and(|(a, b)| are_a_pair(a, b))
    };
    let again = |id: &ecad_model::RepresentationId| {
        drawn(doc, id).is_some_and(|r| r.role.part() == Some(PartRole::Additional))
            && all.iter().any(|o| o != id && !pair(o, id) && !points(id).is_disjoint(&points(o)))
    };
    let second = *all.iter().find(|id| again(id))?;
    let first = drawn(doc, &second)?;
    let all: Vec<_> = all.into_iter().filter(|o| !pair(o, &second)).collect();
    let mut at = crate::references::devices::places::Places::new(doc);
    let where_all: Vec<String> = all.iter().filter_map(|id| drawn(doc, id)).map(|r| at.text(r.page, anchor(doc, r))).collect();
    Some(Check {
        kind: Kind::SecondCoil,
        page: Some(first.page),
        at: anchor(doc, first),
        object: Object::Device(c),
        said: Sentence::new("{who} has its coil drawn {n} times ({places}): one may be another device's")
            .with("who", Fill::own(crate::devices::tags::tag_words(doc, c)))
            .with("n", all.len())
            .with("places", Fill::names(all.iter().map(|h| About::Symbol(*h)), where_all.join(", "))),
        fix: None,
    })
}
