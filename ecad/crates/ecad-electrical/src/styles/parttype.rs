//! Part types of the project's own: the `parttype` catalogue, what **Save as type** on an accessory keeps for the next
//! one. A type is its name and nothing else; the built-in kinds are [`PartType::BUILT_IN`] and are not listed here.
//!
//! An accessory of a listed type names its entry ([`PartType::Listed`]), so a rename shows everywhere and nothing else is
//! written. A typed name is that accessory's alone. [`follow`], a pass of every edit and merge, keeps the two in step: a
//! deleted type leaves its accessories its name, and a name that is put on the list links the accessories that have it.

use std::collections::BTreeMap;

use ecad_model::objects::parts::{PART_TYPE_KEY, PartType};
use ecad_model::objects::styles::StyleBody;
use ecad_model::registry::styles::{Catalogue, exists, name, no_implicit, no_reach, rows};
use ecad_model::registry::{Entry, Value};
use ecad_model::{Device, DeviceId, Document, ObjectRef, Op, StyleCatalogue, StyleRef};

use crate::CmdError;

fn choices() -> Vec<&'static Entry> {
    Vec::new()
}

/// The part type catalogue.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: StyleCatalogue::PartType,
    plural: "Part types",
    one: "Part type",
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

fn set(b: &mut StyleBody, key: &str, _: Option<&str>) -> Result<(), ecad_model::registry::styles::Refused> {
    match b {
        StyleBody::PartType(_) => Err(ecad_model::registry::styles::Refused(format!("Part types have no field {key:?}."))),
        other => Err(super::wrong_body(other, CATALOGUE.one)),
    }
}

/// The devices with an accessory of listed type `id`.
fn devices_of(doc: &Document, id: &StyleRef) -> impl Iterator<Item = DeviceId> {
    let of = |o| if let ObjectRef::Device(d) = o { Some(d) } else { None };
    doc.style_users(PART_TYPE_KEY, &id.text()).filter_map(of).collect::<Vec<_>>().into_iter()
}

/// `t` as it is shown and typed: a listed type by its name on the list; `None` when the list has no such type.
pub fn shown(doc: &Document, t: &PartType) -> Option<PartType> {
    match t {
        PartType::Listed(id) if !exists(doc, &CATALOGUE, id) => None,
        PartType::Listed(id) => ecad_model::objects::parts::PartTypeName::new(&name(doc, &CATALOGUE, id)).ok().map(PartType::Custom),
        own => Some(own.clone()),
    }
}

/// Moves each accessory of `d` from the listed type `id` to `to`.
fn retype(d: &mut Device, id: &StyleRef, to: Option<&PartType>) {
    for a in d.accessories.iter_mut().filter(|a| a.listed_type() == Some(id)) {
        a.part_type = to.cloned();
    }
}

/// The ops moving every accessory of listed type `id` to the listed type `to`.
pub(crate) fn move_users(doc: &Document, id: &StyleRef, to: &StyleRef) -> Vec<Op> {
    let moved = |d: DeviceId| {
        let before = doc.devices().get(&d)?.clone();
        let mut after = before.clone();
        retype(&mut after, id, Some(&PartType::Listed(to.clone())));
        Some(Op::ModifyDevice { id: d, before, after })
    };
    devices_of(doc, id).filter_map(moved).collect()
}

/// What `ops` on the list mean for the accessories: those of a type deleted keep its name as their own, and those with
/// the name of a type added or renamed become that type. Reads the devices only when a type gets a name.
pub(crate) fn follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let mut edits: BTreeMap<DeviceId, Device> = BTreeMap::new();
    let mut edit = |d: DeviceId, change: &dyn Fn(&mut Device)| {
        if let Some(now) = doc.devices().get(&d) {
            change(edits.entry(d).or_insert_with(|| now.clone()));
        }
    };
    for op in ops {
        let Op::SetStyle { catalogue: StyleCatalogue::PartType, id, before, after, .. } = op else { continue };
        let was = before.as_ref().and_then(|r| r.name.clone());
        if !exists(doc, &CATALOGUE, id) {
            let own = was.map(PartType::Custom);
            for d in devices_of(doc, id) {
                edit(d, &|d| retype(d, id, own.as_ref()));
            }
        } else if let Some(called) = after.as_ref().and_then(|r| r.name.clone()).filter(|n| was.as_ref() != Some(n)) {
            let has = |a: &ecad_model::objects::parts::Accessory| matches!(&a.part_type, Some(PartType::Custom(n)) if n.as_str().eq_ignore_ascii_case(called.as_str()));
            for (d, _) in doc.devices().iter().filter(|(_, d)| d.accessories.iter().any(has)) {
                edit(*d, &|d| d.accessories.iter_mut().filter(|a| has(a)).for_each(|a| a.part_type = Some(PartType::Listed(id.clone()))));
            }
        }
    }
    let op = |(id, after): (DeviceId, Device)| Some(Op::ModifyDevice { id, before: doc.devices().get(&id)?.clone(), after });
    edits.into_iter().filter_map(op).collect()
}

/// The names of the project's own part types, as its list has them.
pub fn names(doc: &Document) -> Vec<String> {
    rows(doc, &CATALOGUE).into_iter().map(|r| r.name).collect()
}

/// The part type `text` says: a built-in's word or name, a type on the project's list by its name or id, or `custom:` and
/// a name of one's own. A name on the list is that listed type, with `custom:` or without.
///
/// # Errors
/// Anything else, naming the types there are.
pub(crate) fn read(doc: &Document, text: &str) -> Result<PartType, CmdError> {
    let listed = |name: &str| rows(doc, &CATALOGUE).into_iter().find(|r| r.name.eq_ignore_ascii_case(name)).map(|r| PartType::Listed(r.id));
    let read = match PartType::parse(text) {
        Some(PartType::Custom(name)) => listed(name.as_str()).or(Some(PartType::Custom(name))),
        Some(PartType::Listed(id)) => exists(doc, &CATALOGUE, &id).then_some(PartType::Listed(id)),
        Some(built_in) => Some(built_in),
        None => listed(text.trim()),
    };
    read.ok_or_else(|| {
        let mut words: Vec<String> = PartType::BUILT_IN.iter().map(|(_, word, _)| (*word).to_string()).collect();
        words.extend(names(doc));
        CmdError::refused(format!("{text:?} is no part type. Use {}, or custom:<name> for one of your own.", words.join(", ")))
    })
}
