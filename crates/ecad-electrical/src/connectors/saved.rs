//! The connector types a project saved: the `connector` catalogue, and what one gives a new connector.
//!
//! # Semantics
//! - A saved type is a pattern ([`SavedConnector`]). A connector made from it takes a copy and does not name it, so changing, renaming
//!   or deleting one changes no connector already drawn.
//! - Its name is not one of the listed types' words or names, so a typed type is one thing ([`read`]).
//! - The default type may be a saved one, by its id. When that is deleted the default goes with it ([`follow`]).

use std::collections::BTreeSet;

use ecad_model::objects::devices::{Connector, ConnectorFamily, PinDescription, PinName};
use ecad_model::objects::parts::{Accessory, Half, PartLine};
use ecad_model::objects::styles::{ConnectorLayout, SavedConnector, StyleBody, StyleRecord};
use ecad_model::registry::styles::{Catalogue, Refused, no_implicit, no_reach, record, rows};
use ecad_model::registry::{Entry, Value};
use ecad_model::{DeviceId, Document, IdAllocator, ObjectRef, Op, StyleCatalogue, StyleLayer, StyleRef};

use crate::CmdError;
use crate::connectors::{self as cn, FamilyRules, Names, families};
use crate::defaults::connectors::BUILDER_FAMILY;
use crate::symbols::Side;

fn choices() -> Vec<&'static Entry> {
    Vec::new()
}

/// The catalogue of saved connector types.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: StyleCatalogue::Connector,
    plural: "Connector types",
    one: "Connector type",
    fields: &[],
    builtins: &[],
    choices,
    project_field: None,
    body,
    typed: None,
    adjust: None,
    set,
    implicit: no_implicit,
    reach: no_reach,
};

fn body<'a>(_: &'a Document, _: &'a StyleBody, _: &str) -> Option<Value<'a>> {
    None
}

fn set(b: &mut StyleBody, key: &str, _: Option<&str>) -> Result<(), Refused> {
    match b {
        StyleBody::Connector(_) => {
            Err(Refused(format!("A saved connector type has no field {key:?} to set. Save it again under its name to change it.")))
        }
        other => Err(crate::styles::wrong_body(other, CATALOGUE.one)),
    }
}

/// The project's saved types: each one's id and name, by name.
pub fn list(doc: &Document) -> Vec<(StyleRef, String)> {
    rows(doc, &CATALOGUE).into_iter().map(|r| (r.id, r.name)).collect()
}

/// Saved type `id`: the project's record, else its standard's.
pub fn get<'a>(doc: &'a Document, id: &StyleRef) -> Option<&'a SavedConnector> {
    let at = |layer| record(doc, layer, StyleCatalogue::Connector, id).and_then(|r| r.body.connector());
    at(StyleLayer::Project).or_else(|| at(StyleLayer::Standard))
}

/// The name of saved type `id`.
pub fn name(doc: &Document, id: &StyleRef) -> String {
    ecad_model::registry::styles::name(doc, &CATALOGUE, id)
}

/// The type a new connector is given.
#[derive(Debug, Clone, PartialEq)]
pub enum Chosen {
    /// A listed one, or a name of one's own.
    Family(ConnectorFamily),
    /// One the project saved.
    Saved(StyleRef),
}

/// The type `text` names: a listed one ([`families::read`]), or a saved one by its name (any case) or its id.
///
/// # Errors
/// It names none, with what there is.
pub fn read(doc: &Document, text: &str) -> Result<Chosen, CmdError> {
    let t = text.trim();
    if let Some(id) = StyleRef::parse(t).filter(|id| !id.is_builtin()) {
        return if get(doc, &id).is_some() {
            Ok(Chosen::Saved(id))
        } else {
            Err(CmdError::refused(format!("The project has no saved connector type {id}.")))
        };
    }
    let unlisted = match families::read(t) {
        Ok(f) => return Ok(Chosen::Family(f)),
        Err(e) => e,
    };
    let saved = list(doc);
    if let Some((id, _)) = saved.iter().find(|(_, n)| n.eq_ignore_ascii_case(t)) {
        return Ok(Chosen::Saved(id.clone()));
    }
    if saved.is_empty() || t.get(..families::CUSTOM.len()).is_some_and(|p| p.eq_ignore_ascii_case(families::CUSTOM)) {
        return Err(unlisted);
    }
    let names: Vec<&str> = saved.iter().map(|(_, n)| n.as_str()).collect();
    Err(CmdError::refused(format!("{unlisted} Saved in this project: {}.", names.join(", "))))
}

/// The type first offered (`connector.builder.family`); Plain where it names a saved type that is not there.
///
/// # Errors
/// A stored text that is no type.
pub fn first(doc: &Document) -> Result<Chosen, CmdError> {
    let text = ecad_model::registry::resolve(doc, &BUILDER_FAMILY, ecad_model::registry::Scope::project()).text();
    match StyleRef::parse(&text) {
        Some(id) if !id.is_builtin() && get(doc, &id).is_none() => Ok(Chosen::Family(ConnectorFamily::Plain)),
        _ => read(doc, &text),
    }
}

/// Whether `text` can be stored as the type first offered: a listed type, a name of one's own, or a saved type's id.
pub(crate) fn storable(text: &str) -> bool {
    families::reads(text) || matches!(StyleRef::parse(text), Some(StyleRef::Own(_)))
}

/// `text`, a stored type, in the words a person reads: a saved type's name, a listed one's, or the name typed.
pub fn shown(doc: &Document, text: &str) -> String {
    match read(doc, text) {
        Ok(Chosen::Family(f)) => f.name().to_string(),
        Ok(Chosen::Saved(id)) => name(doc, &id),
        Err(_) => ConnectorFamily::Plain.name().to_string(),
    }
}

/// Why `r` may not be a record of this catalogue: a name that is a listed type's, or no pins.
pub(crate) fn refused(r: &StyleRecord) -> Option<String> {
    if let Some(n) = r.name.as_ref().map(|n| n.as_str())
        && (families::reads(n) || crate::styles::custom::is_word(n) || n.trim_start().starts_with('#'))
    {
        return Some(format!("{n} is a connector type already; choose another name."));
    }
    let named = r.body.connector()?.pins();
    if named.is_empty() {
        return Some("A connector type has its pins. Save one from the connector builder, or from a connector's Properties.".into());
    }
    cn::check_list(&named).err().map(|e| e.to_string())
}

/// `list` as a new connector is given it: numbers or letters where that is what it says, so that nothing is stored twice.
pub fn names_of(list: Vec<String>) -> Names {
    let n = list.len();
    let plain = [Names::Numbers, Names::Letters].into_iter().find(|names| cn::names_for(names, n).is_ok_and(|v| v == list));
    plain.unwrap_or(Names::List(list))
}

/// What a saved type gives a new connector of `halves`: its own values, and the parts of the halves placed.
pub(crate) fn fill(doc: &Document, from: &SavedConnector, halves: Side, leave_out: &BTreeSet<usize>, d: &mut ecad_model::Device) {
    let placed = |half: Half| match half {
        Half::Socket => halves != Side::Plug,
        Half::Plug => halves != Side::Socket,
    };
    let ecad_model::DeviceType::Connector(x) = &mut d.device_type else { return };
    let s = &from.connector;
    (x.rated_current, x.rated_voltage, x.ip_rating, x.cross_section_max) = (s.rated_current, s.rated_voltage, s.ip_rating, s.cross_section_max);
    if placed(Half::Socket) {
        x.socket = s.socket.clone();
    }
    if placed(Half::Plug) {
        x.plug = s.plug.clone();
    }
    if !from.part.is_blank() {
        d.main = Some(Box::new(from.part.clone()));
    }
    let taken = from.accessories.iter().enumerate().filter(|(i, a)| !leave_out.contains(&(i + 1)) && a.half.is_none_or(placed));
    d.accessories.extend(taken.map(|(_, a)| {
        // A type of one's own is the project's entry of that name, where it has one.
        let own = a.part_type.as_ref().map(|t| crate::styles::parttype::read(doc, &t.to_string()).unwrap_or_else(|_| t.clone()));
        Accessory { part_type: own, ..a.clone() }
    }));
}

/// Connector `c` as it stands, as a type to save.
///
/// # Errors
/// It is no connector with halves.
pub fn of_device(doc: &Document, c: DeviceId) -> Result<SavedConnector, CmdError> {
    let (d, x) = doc
        .devices()
        .get(&c)
        .and_then(|d| Some((d, d.device_type.as_connector().filter(|x| x.mating)?)))
        .ok_or_else(|| CmdError::refused(cn::not_a_connector(doc, c)))?;
    let drawn = cn::drawn(doc, c);
    let pins = cn::pins_of(doc, c, &drawn);
    Ok(SavedConnector {
        connector: Connector { pins: None, pin_names: cn::typed_names(&pins)?, ..x.clone() },
        part: d.main.as_deref().cloned().unwrap_or_default(),
        accessories: d.accessories.iter().map(|a| own(doc, a)).collect(),
        // Pins drawn one by one may be a row or lie on wires: the drawing does not say, so neither does the type.
        layout: (!cn::whole_halves(doc, c).is_empty()).then_some(ConnectorLayout::Row),
    })
}

/// Accessory `a` standing by itself: nothing of it names the project's lists or a sub-item.
fn own(doc: &Document, a: &Accessory) -> Accessory {
    let part_type = a.part_type.as_ref().and_then(|t| crate::styles::parttype::shown(doc, t));
    Accessory { part_type, applies_to: Vec::new(), ..a.clone() }
}

/// What the builder was told, as a type to save: `from` is the saved type it started from.
pub(crate) fn built(
    doc: &Document, family: ConnectorFamily, pins: &[String], descriptions: impl IntoIterator<Item = (PinName, PinDescription)>,
    from: Option<&SavedConnector>, leave_out: &BTreeSet<usize>, pieces: Vec<Accessory>, layout: ConnectorLayout,
) -> Result<SavedConnector, CmdError> {
    let mut out = SavedConnector::default();
    let x = Connector { family, mating: true, ..Connector::default() };
    let mut d = ecad_model::Device { device_type: ecad_model::DeviceType::Connector(Box::new(x)), ..ecad_model::Device::default() };
    if let Some(from) = from {
        fill(doc, from, Side::Both, leave_out, &mut d);
    }
    out.accessories = d.accessories.iter().chain(&pieces).map(|a| own(doc, a)).collect();
    out.part = d.main.map_or_else(PartLine::default, |p| *p);
    if let ecad_model::DeviceType::Connector(x) = d.device_type {
        out.connector = *x;
    }
    out.connector.pin_names = cn::typed_names(pins)?;
    out.connector.pin_descriptions = descriptions.into_iter().collect();
    out.layout = Some(layout);
    Ok(out)
}

/// The ops saving `pattern` as `name`; one of that name takes its place with `replace`. With them its id.
///
/// # Errors
/// A name that is not one, a listed type's, or one there already without `replace`.
pub(crate) fn plan_save(
    doc: &Document, ids: &mut IdAllocator, name: &str, replace: bool, pattern: SavedConnector,
) -> Result<(StyleRef, Vec<Op>), CmdError> {
    let name = name.trim();
    if !ecad_model::objects::styles::is_name(name) {
        return Err(CmdError::refused(crate::styles::commands::styles::STYLE_NEEDS_NAME));
    }
    let there = list(doc).into_iter().find(|(_, n)| n.eq_ignore_ascii_case(name));
    if there.is_some() && !replace {
        return Err(CmdError::in_use(
            name.to_string(),
            format!("A connector type is already called {name:?}; `replace` puts this one in its place."),
        ));
    }
    // One the standard has is replaced for this project alone, by a record over it.
    let id = there.map_or_else(|| StyleRef::Own(ids.fresh::<u128>()), |(id, _)| id);
    let after = StyleRecord::new(name, StyleBody::Connector(Box::new(pattern)));
    crate::styles::check_record(doc, &CATALOGUE, &id, StyleLayer::Project, &after)?;
    let before = record(doc, StyleLayer::Project, StyleCatalogue::Connector, &id).cloned();
    if before.as_ref() == Some(&after) {
        return Ok((id, Vec::new()));
    }
    Ok((id.clone(), vec![Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::Connector, id, before, after: Some(after) }]))
}

/// The default type goes with the saved type it names: on the document after an edit's `ops`, the ops clearing it.
pub(crate) fn follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let mut out = Vec::new();
    for op in ops {
        let Op::SetStyle { catalogue: StyleCatalogue::Connector, id, after: None, .. } = op else { continue };
        if get(doc, id).is_some() {
            continue;
        }
        for (object, held) in [(ObjectRef::Project, Some(doc.display())), (ObjectRef::Standard, doc.standard().map(|s| &s.values))] {
            let before = held.and_then(|p| p.get(BUILDER_FAMILY.key)).filter(|v| StyleRef::parse(v).as_ref() == Some(id));
            let clear = before.map(|v| Op::SetProperty { object, key: BUILDER_FAMILY.key.to_string(), before: Some(v.clone()), after: None });
            out.extend(clear.filter(|op| !out.contains(op)));
        }
    }
    out
}
