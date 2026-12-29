//! What works a contact: a device with contacts and nothing that works them.
//!
//! # Semantics
//! - **Nothing works it** ([`nothing_works_it`]): a relay, contactor or solid-state relay with a contact drawn and no
//!   symbol that could be its coil or input, on any page. A device worked by hand, a protective device (a breaker, a motor
//!   breaker, an overload) and a sensor work their own contacts. A sub-part is worked by the device it belongs to, and an
//!   auxiliary block by the device it is linked to.

use ecad_model::objects::devices::Operator;
use ecad_model::objects::user::LinkKind;
use ecad_model::{DeviceType, Form, PartRole, Representation};

use super::*;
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
