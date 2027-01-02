//! The rules of `setprop`:
//! [`PROP_RULES`], one table saying, per property key, which rule checks the value and builds the
//! change. `setprop` on one object and on several devices (`devices`) both walk it
//! ([`rule_for`]), so the two paths cannot drift apart.
//!
//! `setprop` itself is a generic command ([`crate::commands::run`]); a function or location goes
//! through [`crate::locations::commands::locations`]'s set, as `setlocation` does.
//!
//! Excludes: the function and location tags themselves ([`crate::locations::commands::locations`]).

pub(crate) mod devices;
pub(crate) mod plc;
pub(crate) mod wires;
use ecad_model::naming::tag::{self, TAG_KEY, TagSlot, TagState};
use ecad_model::{AidId, CableId, DeviceId, Document, IdAllocator, ObjectRef, Op, Properties, RepresentationId, Subject, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::MAX_HANDLES;
use crate::commands::input::{Bounded, OrNull, nullable};
use crate::commands::names::DeviceOrHalf;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request, State};
use crate::devices::tags::{Holder, TagHigh};
use crate::error::CmdError;
use crate::locations::commands::locations::{self, MAX_DEVICES};
use crate::locations::designations::Aspect;

/// The refusal of `tag` on several devices at once.
pub(crate) const ONE_TAG_PER_DEVICE: &str = "Tags are one per device.";

/// The refusal of changing a provisional tag's state: Finalise or Renumber gives it
/// its number, and typing `-K?` makes one.
pub(crate) const PROVISIONAL_FIXED: &str = "A provisional tag's state can't be set; give it a number first (Finalise).";

/// A row's check: the value to store for `key` on `object` (`None` clears it), or the refusal.
pub type Check = fn(&Document, &ecad_model::registry::data::Registry, ObjectRef, &str, Option<&str>) -> Result<Option<String>, CmdError>;

/// A row's plan for a key that became a struct field: the `Modify*` op recording the
/// whole record (`None`: unchanged), or the refusal.
pub type Plan = fn(&Document, ObjectRef, &str, Option<&str>) -> Result<Option<Op>, CmdError>;

/// A row's plan for a key that is kept on the connection points of a device: a `ModifyConnectionPoint` for each that changes.
pub type PlanPoints = fn(&Document, DeviceId, &str, Option<&str>) -> Result<Vec<Op>, CmdError>;

/// How a row of [`PROP_RULES`] builds the change.
#[derive(Clone, Copy)]
pub enum Build {
    /// A function or location tag of the project's list: [`crate::locations::commands::locations::plan_set`],
    /// for all the devices at once. It claims by key alone ([`crate::locations::commands::locations::aspect_property`]).
    Aspect,
    /// The tag: typing one fixes it, `-K?` takes the next provisional one, a
    /// tag another device or cable holds needs a conflict answer ([`plan_tag`]). One object only.
    Tag,
    /// A device property: checked; a tag another device holds merges the two
    /// with `merge` ([`plan_device`]).
    Device(Check),
    /// A value the check reads (and may store canonically): one `SetProperty` per object
    /// ([`plan_value`]).
    Value(Check),
    /// A key that is a struct field: one `Modify*` op per object ([`plan_record`]).
    Record(Plan),
    /// A key kept on the connection points of a device.
    Points(PlanPoints),
    /// What the timer of a device does, or its time ([`crate::devices::commands::timer::typed`]): its symbols follow.
    Timer,
}

/// One row of [`PROP_RULES`].
pub struct PropRule {
    /// What the row covers, in words.
    pub what: &'static str,
    /// Whether the row decides `key` on `object`.
    pub claims: fn(&Document, ObjectRef, &str) -> bool,
    /// How it builds the change.
    pub build: Build,
}

/// The last row: a key no rule claims is no property of the object.
const NO_SUCH_KEY: PropRule = PropRule { what: "no such property", claims: |_, _, _| true, build: Build::Value(display_value) };

/// Every property rule of `setprop`, in the order they are asked: the first row that claims a
/// key on an object decides it. Both the one-object and the several-device paths walk it.
pub static PROP_RULES: &[PropRule] = &[
    PropRule {
        what: "function or location",
        claims: |_, o, k| is_component(o) && crate::locations::commands::locations::aspect_property(k).is_some(),
        build: Build::Aspect,
    },
    PropRule { what: "tag", claims: |_, o, k| k == TAG_KEY && tagged(o), build: Build::Tag },
    PropRule {
        what: "sub-part",
        claims: |_, o, k| {
            is_component(o) && matches!(k, crate::devices::commands::sub_part::PART_OF_KEY | crate::devices::commands::sub_part::PART_NAME_KEY)
        },
        build: Build::Record(sub_part_record),
    },
    PropRule {
        what: "a device's main part (partset's rules)",
        claims: |_, o, k| is_component(o) && crate::reports::commands::parts::MAIN_KEYS.contains(&k),
        build: Build::Record(|doc, o, k, v| match o {
            ObjectRef::Device(c) => crate::reports::commands::parts::field_edit(doc, c, k, v),
            _ => Err(CmdError::NotFound(ecad_model::Noun::Device)),
        }),
    },
    PropRule {
        what: "what a fuse supplies",
        claims: |_, o, k| is_component(o) && crate::reports::fuses::is_serves_key(k),
        build: Build::Record(crate::reports::fuses::serves_record),
    },
    PropRule {
        what: "strip data",
        claims: |_, o, k| is_component(o) && crate::terminal_strips::parts::moved_key(k).is_some(),
        build: Build::Value(moved_value),
    },
    PropRule { what: "device property", claims: |_, o, k| is_device_property(o, k), build: Build::Device(device_value) },
    PropRule {
        what: "wire, junction or reference arrow",
        claims: |doc, o, k| !matches!(crate::wires::commands::wires::setprop_rule(doc, o, k, None), Ok(None)),
        build: Build::Value(wire_value),
    },
    PropRule {
        what: "connector",
        claims: |doc, o, k| component(o).is_some_and(|c| crate::connectors::setprop_value(doc, c, k, None).is_some()),
        build: Build::Value(connector_value),
    },
    PropRule {
        what: "strip terminal defaults",
        claims: |doc, o, k| ecad_model::naming::keys::in_area(k, ecad_model::naming::keys::Area::TerminalBlock) && strip(doc, o).is_some(),
        build: Build::Value(connection_point_default_value),
    },
    PropRule {
        what: "PLC slot",
        claims: |doc, o, k| component(o).is_some_and(|c| crate::plc::setprop_rule(doc, c, k, None).is_some()),
        build: Build::Value(plc_value),
    },
    PropRule { what: "rating", claims: |_, o, k| is_component(o) && crate::symbols::rules::is_rating_key(k), build: Build::Value(rating_value) },
    PropRule {
        what: "parts and items",
        claims: |_, o, k| component(o).is_some() && crate::reports::bom::is_bom_key(k),
        build: Build::Record(|doc, o, k, v| match component(o) {
            Some(c) => crate::reports::accessories::key_record(doc, c, k, v),
            None => Err(CmdError::NotFound(ecad_model::Noun::Device)),
        }),
    },
    PropRule {
        what: "a user field, by the name shown",
        claims: |doc, o, k| crate::user_fields::is_named(doc, o, k),
        build: Build::Record(crate::user_fields::setprop),
    },
    PropRule { what: "display choices and defaults values", claims: |_, o, _| is_component(o), build: Build::Value(display_value) },
    NO_SUCH_KEY,
];

/// The row of [`PROP_RULES`] that decides `key` on `object`.
pub fn rule_for(doc: &Document, object: ObjectRef, key: &str) -> &'static PropRule {
    KIND_RULES.iter().flat_map(|rows| rows.iter()).chain(PROP_RULES).find(|r| (r.claims)(doc, object, key)).unwrap_or(&NO_SUCH_KEY)
}

/// `setprop` of a `Record` row on one object: its `Modify*` op, `None` when unchanged.
///
/// # Errors
/// The row's refusal; a row of another kind.
pub(crate) fn plan_record(doc: &Document, object: ObjectRef, key: &str, typed: Option<&str>) -> Result<Option<Op>, CmdError> {
    match rule_for(doc, object, key).build {
        Build::Record(plan) => plan(doc, object, key, as_its_part(doc, object, key, typed).as_deref()),
        Build::Aspect | Build::Tag | Build::Device(_) | Build::Value(_) | Build::Points(_) | Build::Timer => {
            Err(CmdError::input("that property is set through its own rule"))
        }
    }
}

/// The value to set for `key`: `typed`, and where that is blank what the part of the device says.
fn as_its_part(doc: &Document, object: ObjectRef, key: &str, typed: Option<&str>) -> Option<String> {
    let own = typed.map(str::to_string);
    let blank = typed.is_none_or(|t| t.trim().is_empty());
    component(object).filter(|_| blank).and_then(|c| crate::libraries::parts::says(doc, c, key)).or(own)
}

fn is_component(o: ObjectRef) -> bool {
    matches!(o, ObjectRef::Device(_))
}

fn component(o: ObjectRef) -> Option<DeviceId> {
    match o {
        ObjectRef::Device(c) => Some(c),
        _ => None,
    }
}

/// `part_of` and `part_name`: the sub-part relation, as `subpart` sets it.
fn sub_part_record(doc: &Document, o: ObjectRef, key: &str, typed: Option<&str>) -> Result<Option<Op>, CmdError> {
    let c = component(o).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    crate::devices::commands::sub_part::setprop_plan(doc, c, key, typed)
}

fn strip(doc: &Document, o: ObjectRef) -> Option<DeviceId> {
    component(o).filter(|c| crate::terminal_strips::strip_of(doc, *c).is_some())
}

/// Whether `o` takes a tag: a device or a cable.
fn tagged(o: ObjectRef) -> bool {
    matches!(o, ObjectRef::Device(_) | ObjectRef::Cable(_))
}

/// Whether `key` on `object` is one of the device properties.
pub(crate) fn is_device_property(object: ObjectRef, key: &str) -> bool {
    is_component(object) && crate::devices::PROPERTIES.iter().any(|(k, _)| *k == key)
}

/// The refusal of a key the object does not have.
pub(crate) fn no_such_key(key: &str) -> CmdError {
    CmdError::refused(format!(
        "There is no property {:?} here. Keep a value of your own in a user field, or say it in the description.",
        crate::cables::clip(key)
    ))
}

/// An object's display choice or its own value of the defaults registry; any other key is refused, so nothing is kept
/// that no rule reads.
///
/// # Errors
/// A key the object does not have; a value the entry does not take.
pub(crate) fn display_value(
    _: &Document, registry: &ecad_model::registry::data::Registry, _: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    let entry = registry.find(key).filter(|e| e.allows(ecad_model::registry::Level::Object)).ok_or_else(|| no_such_key(key))?;
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) if entry.parse(v).is_some() => Ok(Some(v.to_string())),
        Some(v) => Err(CmdError::refused(format!("{:?} is not a value of {}.", crate::cables::clip(v), entry.label))),
    }
}

fn device_value(
    doc: &Document, _: &ecad_model::registry::data::Registry, _: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    crate::devices::json::property_value(doc, key, value)
}

fn wire_value(
    doc: &Document, _: &ecad_model::registry::data::Registry, o: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    Ok(crate::wires::commands::wires::setprop_rule(doc, o, key, value)?.unwrap_or_else(|| value.map(str::to_string)))
}

fn connector_value(
    doc: &Document, _: &ecad_model::registry::data::Registry, o: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    match component(o).and_then(|c| crate::connectors::setprop_value(doc, c, key, value)) {
        Some(r) => r,
        None => Ok(value.map(str::to_string)),
    }
}

fn connection_point_default_value(
    _: &Document, _: &ecad_model::registry::data::Registry, _: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    match crate::defaults::terminal_blocks::setprop_value(key, value) {
        Some(r) => r,
        None => Ok(value.map(str::to_string)),
    }
}

fn plc_value(
    doc: &Document, _: &ecad_model::registry::data::Registry, o: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    match component(o).and_then(|c| crate::plc::setprop_rule(doc, c, key, value)) {
        Some(r) => r,
        None => Ok(None),
    }
}

fn rating_value(
    doc: &Document, _: &ecad_model::registry::data::Registry, o: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    crate::symbols::rules::setprop_rule(doc, o, key, value)
}

fn moved_value(_: &Document, _: &ecad_model::registry::data::Registry, _: ObjectRef, key: &str, _: Option<&str>) -> Result<Option<String>, CmdError> {
    Err(CmdError::refused(crate::terminal_strips::parts::moved_key(key).unwrap_or("That key is not written with `setprop`.")))
}

// ---------------------------------------------------------------- the key

/// Refuse a key `setprop` never writes: `text.` keys are written by the text commands only.
///
/// # Errors
/// [`ecad_model::look::RESERVED_KEY`].
pub fn reserved(key: &str) -> Result<(), CmdError> {
    match ecad_model::look::is_reserved_key(key) {
        true => Err(CmdError::refused(ecad_model::look::RESERVED_KEY)),
        false => Ok(()),
    }
}

/// The key `setprop` writes on component `c` for a typed `key`: on a PLC slot with channels,
/// `channels` is its channel count (`plc.channels`, pack re-run bug 7), as `connection_points` is a strip's
/// offer; on anything else the key as typed.
pub(crate) fn component_key(doc: &Document, c: DeviceId, key: &str) -> String {
    if key.trim() == "channels" && crate::plc::slot_kind_of(doc, c).is_some_and(|t| t.has_channels() || t.keeps_channels()) {
        crate::plc::node::CHANNELS_KEY.to_string()
    } else {
        key.to_string()
    }
}

// ---------------------------------------------------------------- values (Device and Value rows)

/// The value `setprop` stores for `key` on `object` by its row of [`PROP_RULES`] (a `Device` or
/// `Value` row): an item first refuses the keys it cannot take.
///
/// # Errors
/// The rule's refusal; a key decided by an `Aspect` or `Fixed` row is refused (those build their
/// change in [`crate::locations::commands::locations::plan_box_set`] and
/// [`crate::locations::commands::locations::plan_set`]).
pub fn value(
    doc: &Document, registry: &ecad_model::registry::data::Registry, object: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    let check = match rule_for(doc, object, key).build {
        Build::Device(f) | Build::Value(f) => f,
        // A device's tag is a device property too: merging into the device that holds it reads it
        // here ([`plan_device`]).
        Build::Tag => device_value,
        Build::Aspect | Build::Record(_) | Build::Points(_) | Build::Timer => {
            return Err(CmdError::input("that property is set through its own rule"));
        }
    };
    check(doc, registry, object, key, value)
}

fn props_of(doc: &Document, o: ObjectRef) -> Option<&Properties> {
    match o {
        ObjectRef::Device(c) => doc.devices().get(&c).map(|x| &x.properties),
        ObjectRef::Wire(c) => doc.wires().get(&c).map(|x| &x.display),
        ObjectRef::Cable(c) => doc.cables().get(&c).map(|x| &x.properties),
        ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard => None,
    }
}

/// A `Value` row's change on one object.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValueSet {
    /// The op, `None` when the value is already stored.
    pub op: Option<Op>,
    /// What the value meant, when it could be read two ways (a typed `2.1` is
    /// position 2, level 1).
    pub note: Option<String>,
}

/// `setprop` of a `Value` row on one object.
///
/// # Errors
/// The rule's refusal; [`CmdError::NotFound`].
pub(crate) fn plan_value(
    doc: &Document, registry: &ecad_model::registry::data::Registry, object: ObjectRef, key: &str, typed: Option<&str>,
) -> Result<ValueSet, CmdError> {
    let after = value(doc, registry, object, key, typed)?;
    let before = match object {
        // A cable's tag and description are fields: read them as `setprop` does.
        ObjectRef::Cable(c) => doc.cables().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?.get(key).map(str::to_string),
        _ => props_of(doc, object).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?.get(key).cloned(),
    };
    if before == after {
        return Ok(ValueSet { op: None, note: None });
    }
    Ok(ValueSet { op: Some(Op::SetProperty { object, key: key.to_string(), before, after }), note: None })
}

/// `setprop {wires: [id…], key, value}`: a value of each wire's own, written to all in one transaction. A refusal on any
/// refuses all.
///
/// # Errors
/// A key that is not one value of a wire's record; no such wire; a value the key does not take.
fn plan_wires(doc: &Document, wires: &[WireId], key: &str, typed: Option<&str>) -> Result<Vec<Op>, CmdError> {
    let mut ops = Vec::new();
    for w in wires.iter().copied().collect::<std::collections::BTreeSet<_>>() {
        let object = ObjectRef::Wire(w);
        match rule_for(doc, object, key).build {
            Build::Record(plan) => ops.extend(plan(doc, object, key, typed)?),
            _ if key == ecad_model::connectivity::wiring::POTENTIAL_KEY => return Err(CmdError::refused(crate::error::msg::USE_POTENTIAL)),
            _ if key.starts_with(ecad_model::connectivity::wiring::WIRE_NUMBER_KEY) => {
                return Err(CmdError::refused(crate::error::msg::USE_WIRENUMBER));
            }
            _ => return Err(CmdError::refused("Set this on one `wire` at a time.")),
        }
    }
    Ok(ops)
}

/// `setprop {devices: [id…], key, value}`: a property written to several devices in one
/// transaction. Each device walks [`PROP_RULES`] as one would on its own:
/// a refusal on any refuses all. A tag is one per device, so `tag` is refused.
///
/// # Errors
/// [`ONE_TAG_PER_DEVICE`], [`CmdError::NotFound`], or the first rule that refuses.
pub(crate) fn plan_many(
    doc: &Document, ids: &mut IdAllocator, registry: &ecad_model::registry::data::Registry, cs: &[DeviceOrHalf], key: &str, typed: Option<&str>,
) -> Result<Vec<Op>, CmdError> {
    if key == TAG_KEY {
        return Err(CmdError::refused(ONE_TAG_PER_DEVICE));
    }
    let mut ops: Vec<Op> = Vec::new();
    // Two halves of one connector are one change of it: the second is planned on the first.
    let mut seen = std::collections::BTreeSet::new();
    let repeated = !cs.iter().all(|c| seen.insert(c.device));
    let mut planned = std::borrow::Cow::Borrowed(doc);
    for of in cs {
        let (doc, c) = (planned.as_ref(), &of.device);
        let comp = doc.devices().get(c).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
        let key = component_key(doc, *c, &crate::connectors::key_of(doc, *of, key)?);
        let o = ObjectRef::Device(*c);
        match rule_for(doc, o, &key).build {
            Build::Record(plan) => {
                if let Some(op) = plan(doc, o, &key, as_its_part(doc, o, &key, typed).as_deref())? {
                    let new = crate::plc::channels::with_pins(doc, op)?;
                    if repeated {
                        apply_all(planned.to_mut(), &new)?;
                        new.into_iter().for_each(|op| add_op(&mut ops, op));
                    } else {
                        ops.extend(new);
                    }
                }
                continue;
            }
            Build::Points(plan) => {
                ops.extend(plan(doc, *c, &key, typed)?);
                continue;
            }
            Build::Timer => {
                // A symbol one device needs is there for the next.
                let new = crate::devices::commands::timer::typed(doc, ids, *c, &key, typed)?;
                apply_all(planned.to_mut(), &new)?;
                ops.extend(new);
                continue;
            }
            Build::Aspect | Build::Tag | Build::Device(_) | Build::Value(_) => {}
        }
        let after = value(doc, registry, o, &key, typed)?;
        let before = comp.properties.get(&key).cloned();
        if before != after {
            let op = Op::SetProperty { object: o, key, before, after };
            if repeated {
                apply_all(planned.to_mut(), std::slice::from_ref(&op))?;
            }
            ops.push(op);
        }
    }
    Ok(ops)
}

/// Apply `ops` to the working copy a plan reads.
fn apply_all(doc: &mut Document, ops: &[Op]) -> Result<(), CmdError> {
    ops.iter().try_for_each(|op| op.apply(doc)).map_err(|e| CmdError::refused(e.to_string()))
}

/// Add `op`; a device already changed takes it in its one change.
fn add_op(ops: &mut Vec<Op>, op: Op) {
    if let Op::ModifyDevice { id, after, .. } = &op {
        for x in ops.iter_mut() {
            if let Op::ModifyDevice { id: had, after: end, .. } = x
                && had == id
            {
                *end = after.clone();
                return;
            }
        }
    }
    ops.push(op);
}

// ---------------------------------------------------------------- device properties

/// A device property's change ([`plan_device`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DeviceSet {
    /// The value is already stored (as stored).
    Unchanged(Option<String>),
    /// One op, with its undo label.
    Set { op: Box<Op>, label: &'static str, value: Option<String> },
    /// The device becomes part of `holder` (a tag another device holds, with `merge`).
    /// `parts` says what became of its parts.
    Merged { ops: Vec<Op>, holder: DeviceId, into: String, before: Option<String>, parts: String },
}

/// `setprop {device, key, value, merge?}` of a device property
/// the value rules; a tag another device holds is refused with the ways
/// forward, unless `merge`, which makes this device part of that one.
///
/// # Errors
/// [`CmdError::NotFound`]; the value rule's refusal; a taken tag without `merge`.
pub(crate) fn plan_device(
    doc: &Document, registry: &ecad_model::registry::data::Registry, ids: &mut IdAllocator, tag_high: &TagHigh, c: DeviceId, key: &str,
    typed: Option<&str>, merge: bool,
) -> Result<DeviceSet, CmdError> {
    let component = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    if key == TAG_KEY && component.part_of.is_some() && typed.is_some_and(|t| !t.trim().is_empty()) {
        return Err(CmdError::refused(crate::devices::commands::sub_part::SUB_PART_TAG));
    }
    let value = value(doc, registry, ObjectRef::Device(c), key, typed)?;
    let before = component.value(key);
    if key == TAG_KEY
        && let Some(t) = &value
        && let Some(holder) = crate::devices::tags::holder_of(doc, &tag::Key::real(t), Some(c))
    {
        if !merge {
            let next = crate::devices::tags::tag_of(doc, c)
                .and_then(tag::parse)
                .or_else(|| tag::parse(t))
                .and_then(|(prefix, _)| tag_high.peek(doc, &prefix).ok());
            let way = match next {
                Some(n) => format!("Set `merge` to true to make this the same device, or choose another tag (the next free one is {n})."),
                None => "Set `merge` to true to make this the same device, or choose another tag.".into(),
            };
            return Err(CmdError::refused(crate::devices::tags::duplicate_words(doc, t, holder, &way)));
        }
        let crate::devices::merge::Merged { ops, parts } = crate::devices::merge::plan_merge(doc, ids, c, holder)?;
        return Ok(DeviceSet::Merged { ops, holder, into: crate::devices::tags::tag_words(doc, holder), before, parts });
    }
    if before == value {
        return Ok(DeviceSet::Unchanged(value));
    }
    let label = if key == TAG_KEY { "Set tag" } else { "Set property" };
    let op = if key == TAG_KEY {
        // A typed tag is fixed with it.
        let after = component.with_tag(value.as_deref(), TagState::Fixed);
        Op::ModifyDevice { id: c, before: component.clone(), after }
    } else {
        Op::SetProperty { object: ObjectRef::Device(c), key: key.to_string(), before, after: value.clone() }
    };
    Ok(DeviceSet::Set { op: Box::new(op), label, value })
}

/// The echo after a merge (with the merged document): `-K2 is now part of -K1 (3 symbols on 1, 2).`
pub(crate) fn merged_device_words(doc: &Document, before: Option<&str>, holder: DeviceId, into: &str) -> String {
    format!(
        "{} is now part of {into} ({} symbols on {}).",
        before.unwrap_or("The device"),
        doc.representations_of(Subject::Device(holder)).count(),
        crate::devices::tags::pages_words(doc, holder)
    )
}

// ---------------------------------------------------------------- tags

/// How a taken tag is resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Swap,
    Merge,
    Next,
}

impl ecad_model::Word for Conflict {
    const ALL: &'static [Conflict] = &[Conflict::Swap, Conflict::Merge, Conflict::Next];
    const WORDS: &'static [&'static str] = &["swap", "merge", "next"];

    fn word(self) -> &'static str {
        match self {
            Conflict::Swap => "swap",
            Conflict::Merge => "merge",
            Conflict::Next => "next",
        }
    }

    fn parse(text: &str) -> Option<Conflict> {
        Self::ALL.iter().copied().find(|c| c.word() == text)
    }
}

/// A conflict answer as a call names it (`same` and `one` are merge, `another` is next).
impl crate::commands::input::Words for Conflict {
    const WORDS: &'static [&'static str] = &["swap", "merge", "next"];

    fn read(text: &str) -> Option<Conflict> {
        match text.trim().to_ascii_lowercase().as_str() {
            "swap" => Some(Conflict::Swap),
            "merge" | "same" | "one" => Some(Conflict::Merge),
            "next" | "another" => Some(Conflict::Next),
            _ => None,
        }
    }
}

/// The conflict answer given; `merge: true` is merge.
pub fn conflict(answer: Option<Conflict>, merge: bool) -> Option<Conflict> {
    answer.or(merge.then_some(Conflict::Merge))
}

/// The tag `o` holds with its state: a device's fields, a cable's fields. The
/// outer `None` is anything else, or an object that is not there.
fn tag_of(doc: &Document, o: ObjectRef) -> Option<Option<tag::Given>> {
    let held = |t: Option<&str>, s: TagState| t.map(|t| tag::Given::new(t, s));
    match o {
        ObjectRef::Device(c) => doc.devices().get(&c).map(|d| held(d.tag(), d.tag.state().unwrap_or_default())),
        ObjectRef::Cable(c) => doc.cables().get(&c).map(|d| held(d.tag(), d.tag.state().unwrap_or_default())),
        _ => None,
    }
}

/// The op giving `o` the tag `given` (`None` clears it): one `ModifyDevice` on a device, one
/// `ModifyCable` on a cable.
fn write_tag(doc: &Document, o: ObjectRef, given: Option<tag::Given>) -> Vec<Op> {
    let (text, state) = match &given {
        Some(g) => (Some(g.text.as_str()), g.state),
        None => (None, TagState::Automatic),
    };
    match o {
        ObjectRef::Device(c) => {
            let Some(d) = doc.devices().get(&c) else { return Vec::new() };
            let after = d.with_tag(text, state);
            if after == *d { Vec::new() } else { vec![Op::ModifyDevice { id: c, before: d.clone(), after }] }
        }
        ObjectRef::Cable(k) => {
            let mut ops = Vec::new();
            Op::edit_cable(doc, &mut ops, k, |c| c.tag = TagSlot::of_text(text, state));
            ops
        }
        ObjectRef::Wire(_) | ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard => Vec::new(),
    }
}

/// `device` or `cable`.
pub fn noun(o: ObjectRef) -> &'static str {
    match o {
        ObjectRef::Cable(_) => "cable",
        _ => "device",
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The refusal of a taken tag, with its ways forward.
fn taken(doc: &Document, tag_high: &TagHigh, o: ObjectRef, given: &tag::Given, holder: Holder) -> crate::TagTaken {
    let next = tag::prefix_of(&given.text).and_then(|px| tag_high.peek(doc, &px).ok());
    crate::TagTaken {
        tag: given.shown().to_string(),
        holder: crate::devices::tags::holder_words_of(doc, holder),
        noun: noun(o),
        holder_noun: noun(holder.object()),
        can_merge: match (o, holder.object()) {
            (ObjectRef::Device(a), ObjectRef::Device(b)) => crate::devices::merge::of_one_kind(doc, a, b),
            (a, b) => noun(a) == noun(b),
        },
        next: next.map(|n| n.to_string()),
    }
}

/// A tag's change ([`plan_tag`]). Tags in the echoes are as drawn (`-K?3`); states are
/// [`TagState`] words in the answers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TagSet {
    /// Nothing to change: the tag it has.
    Unchanged(Option<String>),
    /// The tag cleared (`slot` is none) or set ("Set tag").
    Set { ops: Vec<Op>, value: Option<String>, slot: TagSlot },
    /// The two tags exchanged ("Swap tags"); `line` is the echo.
    Swapped { ops: Vec<Op>, value: String, other: ObjectRef, other_value: String, line: String },
    /// Two cables made one: this one's members join `into` ("Merge into …").
    MergedCable { ops: Vec<Op>, into: CableId, tag: String, before: Option<String> },
    /// The next free tag of the prefix taken instead ("Set tag"); `line` is the echo.
    Next { ops: Vec<Op>, value: String, slot: TagSlot, line: String },
}

/// `setprop {device|cable, key: "tag", value, conflict?}`: the typed text is
/// read once ([`tag::enter`]); a typed tag is fixed with it; `-K?` takes the next provisional
/// number; a tag another device or cable holds needs `conflict`. Merging two devices is
/// [`plan_device`]'s (labels, contacts, connection points), so `Conflict::Merge` on a device does not
/// come here. `tag_high` is caught up.
///
/// # Errors
/// [`CmdError::NotFound`]; a tag that does not read; a connector's half tag; a taken tag without a
/// conflict answer, or with one that does not apply.
pub(crate) fn plan_tag(
    doc: &Document, tag_high: &mut TagHigh, o: ObjectRef, typed: Option<&str>, conflict: Option<Conflict>,
) -> Result<TagSet, CmdError> {
    let before = tag_of(doc, o).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    if let ObjectRef::Device(c) = o
        && doc.devices().get(&c).is_some_and(|d| d.part_of.is_some())
        && typed.is_some_and(|t| !t.trim().is_empty())
    {
        return Err(CmdError::refused(crate::devices::commands::sub_part::SUB_PART_TAG));
    }
    let value = match typed.map(str::trim).filter(|v| !v.is_empty()) {
        None => None,
        Some(v) => Some(match enter_tag_value(v, crate::defaults::print::tag_style(doc))? {
            tag::Entry::Next(px) => tag::Given::new(tag_high.next_provisional_in(doc, &px), TagState::Provisional),
            tag::Entry::Tag(g) => g,
        }),
    };
    let Some(given) = value else {
        let ops = write_tag(doc, o, None);
        if ops.is_empty() {
            return Ok(TagSet::Unchanged(None));
        }
        return Ok(TagSet::Set { ops, value: None, slot: TagSlot::None });
    };
    let t = given.shown();
    // A provisional tag's state is not changed here, nor is a tag given the state provisional: Finalise
    // gives it its number, and typing `-K?` makes one.
    if let Some(now) = &before
        && now.text == given.text
        && now.state != given.state
        && (now.state.is_provisional() || given.state.is_provisional())
    {
        return Err(CmdError::refused(PROVISIONAL_FIXED));
    }
    // A connector's half tag is not free for another device.
    if !given.state.is_provisional()
        && let Some(Ok((c, Some(side), None))) = crate::connectors::resolve(doc, &given.text)
        && ObjectRef::Device(c) != o
    {
        return Err(CmdError::refused(format!("{t} is the {} half of {}. Pick another tag.", side.word(), crate::devices::tags::tag_words(doc, c))));
    }
    let Some(holder) = crate::devices::tags::variable_holder(doc, &given.key(), Some(o)) else {
        let ops = write_tag(doc, o, Some(given.clone()));
        if ops.is_empty() {
            return Ok(TagSet::Unchanged(Some(t)));
        }
        return Ok(TagSet::Set { ops, value: Some(t), slot: TagSlot::of_text(Some(&given.text), given.state) });
    };
    let same_kind = matches!((o, holder), (ObjectRef::Device(_), Holder::Device(_)) | (ObjectRef::Cable(_), Holder::Cable(_)));
    match conflict {
        None => Err(CmdError::TagTaken(Box::new(taken(doc, tag_high, o, &given, holder)))),
        Some(Conflict::Swap) => {
            if !same_kind {
                return Err(CmdError::refused(format!("{t} is a {}; swap needs two of a kind. Give conflict: \"next\".", noun(holder.object()))));
            }
            let Some(mine) = before else {
                return Err(CmdError::refused(format!("This {} has no tag to give the other; give conflict: \"next\" or \"merge\".", noun(o))));
            };
            let h = holder.object();
            // Each tag moves with its state.
            let mut ops = write_tag(doc, o, Some(given.clone()));
            ops.extend(write_tag(doc, h, Some(mine.clone())));
            let other = if mine.state.is_provisional() { format!("provisional {}", mine.shown()) } else { mine.shown() };
            let line = format!("Swapped: this is {t}, the other is now {other}.");
            Ok(TagSet::Swapped { ops, value: t, other: h, other_value: mine.shown(), line })
        }
        Some(Conflict::Merge) => {
            // Two cables: the members join the holder; the slash follows.
            let (ObjectRef::Cable(from), Holder::Cable(into)) = (o, holder) else {
                return Err(CmdError::refused(format!(
                    "{t} is a {}; only two of a kind can be one. Give conflict: \"next\".",
                    noun(holder.object())
                )));
            };
            // One join for the merge and for setprop.
            let ops = ecad_model::document::doc::cable::join_cables(doc, from, into)?;
            Ok(TagSet::MergedCable { ops, into, tag: t, before: before.map(|g| g.shown()) })
        }
        Some(Conflict::Next) => {
            let px = tag::prefix_of(&given.text).ok_or_else(|| CmdError::refused(format!("{t} has no number to follow; type another tag.")))?;
            let next = if given.state.is_provisional() {
                tag::Given::new(tag_high.next_provisional_in(doc, &px), TagState::Provisional)
            } else {
                // The next free number is a typed choice of the person: fixed, as a typed tag is.
                tag::Given::new(tag_high.next_in(doc, &px)?, TagState::Fixed)
            };
            let ops = write_tag(doc, o, Some(next.clone()));
            let line = format!("{} is now {}.", before.map_or_else(|| format!("The {}", noun(o)), |g| g.shown()), next.shown());
            Ok(TagSet::Next { ops, value: next.shown(), slot: TagSlot::of_text(Some(&next.text), next.state), line })
        }
    }
}

/// The echo after two cables became one (with the merged document): `-W2 is now part of -W1
/// (5 wires).`
pub(crate) fn merged_cable_words(doc: &Document, before: Option<&str>, tag: &str, into: CableId) -> String {
    let n = doc.cables().get(&into).map_or(0, |c| c.cores.len());
    format!("{} is now part of {tag} ({}).", before.unwrap_or("The cable"), plural(n, "wire", "wires"))
}

/// The device or cable a tag answer names, under its parameter's word.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(untagged)]
pub enum TagHolder {
    /// A device.
    Device {
        /// The device.
        device: DeviceId,
    },
    /// A cable.
    Cable {
        /// The cable.
        cable: CableId,
    },
}

impl TagHolder {
    /// The device or cable `o` is (none for anything else).
    pub fn of(o: ObjectRef) -> Option<TagHolder> {
        match o {
            ObjectRef::Device(component) => Some(TagHolder::Device { device: component }),
            ObjectRef::Cable(cable) => Some(TagHolder::Cable { cable }),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The command (generic: crate::commands::run)

/// Sets a property of one object (`device`, `wire` or `cable`), or of several devices, wires or drawing aids in
/// one transaction (not `tag`). A device's or cable's tag: typed text fixes it, -K? is the next provisional, and
/// a tag another device or cable holds needs `conflict`; `tag` also takes {"state":
/// "automatic"|"fixed"|"provisional", "tag": "-K1"}. Null clears the property.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct SetpropParams {
    /// A device (or any component). Named by a connector half's tag (-X10.P), the half's own location,
    /// description, manufacturer and manufacturer_part_no are set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceOrHalf>,
    /// Several devices, in one transaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devices: Option<Bounded<DeviceOrHalf, 0, MAX_HANDLES>>,
    /// Drawing aids, in one transaction: continuations' `name`, `caption` or `direction`,
    /// location boxes' `function`, `location` or `panel_temperature`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aids: Option<Bounded<AidId, 0, MAX_HANDLES>>,
    /// A wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// Several wires, in one transaction: their `size`, `colours`, `length` or a rating input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wires: Option<Bounded<WireId, 1, MAX_HANDLES>>,
    /// A cable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
    /// A cable's reference end: its `direction` (`To` or `From`), or its `link` (the end it is linked to; null for none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<RepresentationId>,
    /// The property's key.
    #[schemars(description = format!("The property's key. A user field of a device or cable is `user.` and its number, 1 to {n}, or the name shown (`user.{n}`, `user.Panel row`).", n = ecad_model::UserFieldNo::COUNT))]
    pub key: String,
    /// The value, or null to clear the property.
    #[serde(deserialize_with = "nullable")]
    #[schemars(required, with = "OrNull<String>")]
    pub value: Option<Option<String>>,
    /// A tag another device or cable holds: swap, merge (also `same` or `one`) or next (also
    /// `another`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<crate::commands::input::Said<Conflict>>,
    /// A device tag another device holds: make this the same device (as conflict merge).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge: Option<bool>,
}

impl SetpropParams {
    /// Property `key` of device `c` set to `value` (none clears it).
    pub fn device(c: DeviceId, key: impl Into<String>, value: Option<String>) -> SetpropParams {
        SetpropParams { device: Some(c.into()), key: key.into(), value: Some(value), ..SetpropParams::default() }
    }

    /// Property `key` of cable `k` set to `value` (none clears it).
    pub fn cable(k: CableId, key: impl Into<String>, value: Option<String>) -> SetpropParams {
        SetpropParams { cable: Some(k), key: key.into(), value: Some(value), ..SetpropParams::default() }
    }

    /// Property `key` of wire `w` set to `value` (none clears it).
    pub fn wire(w: WireId, key: impl Into<String>, value: Option<String>) -> SetpropParams {
        SetpropParams { wire: Some(w), key: key.into(), value: Some(value), ..SetpropParams::default() }
    }

    /// Property `key` of each of `wires` set to `value` (none clears it), as one step.
    pub fn wires(wires: Vec<WireId>, key: impl Into<String>, value: Option<String>) -> SetpropParams {
        SetpropParams { wires: Some(Bounded(wires)), key: key.into(), value: Some(value), ..SetpropParams::default() }
    }
}

/// How many objects a `setprop` of several devices or aids changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct ManyChanged {
    /// Always true.
    pub changed: bool,
    /// How many changed, under their word.
    #[serde(flatten)]
    pub count: locations::SetCount,
    /// What of the value was not stored, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Two devices made one by a tag.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MergedDevice {
    /// Always true.
    pub changed: bool,
    /// Always true.
    pub merged: bool,
    /// The device kept.
    pub device: DeviceId,
    /// Its tag.
    pub tag: String,
    /// What happened, in words.
    pub message: String,
}

/// Two cables made one by a tag.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MergedCable {
    /// Always true.
    pub changed: bool,
    /// Always true.
    pub merged: bool,
    /// The cable kept.
    pub cable: CableId,
    /// Its tag.
    pub tag: String,
    /// What happened, in words.
    pub message: String,
}

/// Two tags swapped.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SwappedTags {
    /// Always true.
    pub changed: bool,
    /// Always true.
    pub swapped: bool,
    /// The tag set.
    pub value: String,
    /// The device or cable that had it.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub other: Option<TagHolder>,
    /// The tag it has now.
    pub other_value: String,
    /// What happened, in words.
    pub message: String,
}

/// A tag set (or cleared).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TagChanged {
    /// Always true.
    pub changed: bool,
    /// The tag as shown (null: cleared).
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub value: Option<String>,
    /// The tag with its state, as stored.
    #[schemars(with = "serde_json::Value")]
    pub tag: TagSlot,
    /// What happened, in words (the next free number taken).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// A device property, or a record row, with the value now stored.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ValueChanged {
    /// Whether it changed.
    pub changed: bool,
    /// The value now stored (null: none).
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub value: Option<String>,
    /// The device, when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// What a rating read as, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Any other property: whether it changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PropChanged {
    /// Whether it changed.
    pub changed: bool,
    /// A note on the value stored, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// What `setprop` answers: one shape per kind of property.
///
/// Untagged, so each shape keeps its keys; tried in order, each by the keys only it has
/// (`location`/`function`, `devices`/`aids`, `merged` with `device` or `cable`, `swapped`,
/// `tag`, `value`), `Changed` last.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum SetpropReply {
    /// A function or location, as `setlocation` answers.
    Aspect(locations::SetAspectReply),
    /// Several devices or aids.
    Many(ManyChanged),
    /// Two devices made one.
    MergedDevice(MergedDevice),
    /// Two cables made one.
    MergedCable(MergedCable),
    /// Two tags swapped.
    Swapped(SwappedTags),
    /// A tag set.
    Tag(TagChanged),
    /// A device property or a record row.
    Value(ValueChanged),
    /// Anything else.
    Changed(PropChanged),
}
impl Reply for SetpropReply {}

impl SetpropReply {
    /// What it says, in words, when it says anything.
    pub fn message(&self) -> Option<&str> {
        match self {
            SetpropReply::Aspect(r) => r.message.as_deref(),
            SetpropReply::Many(r) => r.message.as_deref(),
            SetpropReply::MergedDevice(r) => Some(&r.message),
            SetpropReply::MergedCable(r) => Some(&r.message),
            SetpropReply::Swapped(r) => Some(&r.message),
            SetpropReply::Tag(r) => r.message.as_deref(),
            SetpropReply::Value(r) => r.message.as_deref(),
            SetpropReply::Changed(r) => r.message.as_deref(),
        }
    }

    /// The device it names: the one kept by a merge, or the one changed.
    /// The value a tag or property set stores as shown (none for the other shapes, or when cleared).
    pub fn value(&self) -> Option<&str> {
        match self {
            SetpropReply::Tag(r) => r.value.as_deref(),
            SetpropReply::Value(r) => r.value.as_deref(),
            _ => None,
        }
    }

    pub fn component(&self) -> Option<DeviceId> {
        match self {
            SetpropReply::MergedDevice(r) => Some(r.device),
            SetpropReply::Value(r) => r.device,
            _ => None,
        }
    }

    /// A property that did not change.
    fn unchanged() -> SetpropReply {
        SetpropReply::Changed(PropChanged { changed: false, message: None })
    }
}

/// The devices a function or location `setprop` names.
fn location_objects(component: Option<DeviceOrHalf>, devices: Option<&[DeviceOrHalf]>) -> Result<Vec<DeviceOrHalf>, CmdError> {
    match devices {
        Some(cs) if cs.len() > MAX_DEVICES => Err(CmdError::refused(format!("at most {MAX_DEVICES} entries in `devices` per call"))),
        Some(cs) => locations::objects(None, Some(cs.to_vec())),
        None => locations::objects(component, None),
    }
}

/// The one object a `setprop` names.
fn one_object(p: &SetpropParams) -> Result<ObjectRef, CmdError> {
    if let Some(c) = p.device {
        Ok(ObjectRef::Device(c.device))
    } else if let Some(c) = p.wire {
        Ok(ObjectRef::Wire(c))
    } else if let Some(c) = p.cable {
        Ok(ObjectRef::Cable(c))
    } else {
        Err(CmdError::refused("`device`, `wire` or `cable` (hex id) is required"))
    }
}

impl SetpropParams {
    /// Whether this sets a function or location on devices.
    fn sets_location(&self) -> bool {
        (self.device.is_some() || self.devices.is_some()) && locations::aspect_property(&self.key).is_some()
    }
}

/// `setprop`.
pub enum Setprop {}
impl Request for Setprop {
    const ID: &'static str = "setprop";
    type Params = SetpropParams;
    type Reply = SetpropReply;
}

impl Generic for Setprop {
    const TITLE: &'static str = "Set Property";
    const STATE: State = State::Conflicts;

    fn check(p: &SetpropParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        reserved(&p.key)?;
        if p.sets_location() {
            return location_objects(p.device, p.devices.as_ref().map(|c| c.0.as_slice())).map(|_| ());
        }
        if p.aids.is_some() || p.devices.is_some() || p.wires.is_some() || p.reference.is_some() {
            return Ok(());
        }
        one_object(p).map(|_| ())
    }

    fn run(p: SetpropParams, cx: &mut Cx<'_>) -> Result<Outcome<SetpropReply>, CmdError> {
        reserved(&p.key)?;
        let object = one_object(&p);
        let key = p.key;
        let typed = p.value.flatten();
        // A function or location (PROP_RULES' first row, which claims by
        // key alone) is stored as an entry key of the project's list, for all the devices at once.
        if (p.device.is_some() || p.devices.is_some())
            && let Some(prop) = locations::aspect_property(&key)
        {
            let objects = location_objects(p.device, p.devices.as_ref().map(|c| c.0.as_slice()))?;
            let a = locations::aspect_of(&prop)?;
            let plan = locations::plan_set(cx.doc, cx.ids, &objects, &prop, typed.as_deref())?;
            return Ok(locations::set_outcome(cx.doc, a, plan, locations::SetObjects::Devices, &mut cx.state).map(SetpropReply::Aspect));
        }
        if let Some(r) = p.reference {
            let change = crate::references::commands::change::plan_end_prop(cx.doc, r, &key, typed.as_deref())?;
            let reply = SetpropReply::Changed(PropChanged { changed: !change.ops.is_empty(), message: change.message.clone() });
            return Ok(Outcome::edit_if_any("Set property", change.ops, reply).echo(change.message));
        }
        // Drawing aids, one transaction: a continuation's name or caption; a
        // location box's function or location (with its proposals, as `setlocation`) or panel
        // temperature.
        if let Some(aids) = p.aids {
            if let Some(a) = Aspect::of_property(&key)
                && aids.0.iter().all(|x| crate::locations::box_values(cx.doc, *x).is_some())
            {
                let plan = locations::plan_box_set(cx.doc, cx.ids, &aids.0, a, typed.as_deref())?;
                return Ok(locations::set_outcome(cx.doc, a, plan, locations::SetObjects::Aids, &mut cx.state).map(SetpropReply::Aspect));
            }
            let ops = crate::continuations::commands::plan_aid_prop(cx.doc, cx.registry, cx.ids, &aids.0, &key, typed.as_deref())?;
            let n = ops.len();
            return Ok(match n {
                0 => Outcome::answer(SetpropReply::unchanged()),
                _ => Outcome::edit(
                    "Set property",
                    ops,
                    SetpropReply::Many(ManyChanged { changed: true, count: locations::SetCount::Aids { aids: n }, message: None }),
                ),
            });
        }
        if let Some(wires) = p.wires {
            let ops = plan_wires(cx.doc, &wires.0, &key, typed.as_deref())?;
            let count = locations::SetCount::Wires { wires: ops.len() };
            return Ok(match ops.len() {
                0 => Outcome::answer(SetpropReply::unchanged()),
                _ => Outcome::edit("Set property", ops, SetpropReply::Many(ManyChanged { changed: true, count, message: None })),
            });
        }
        // Several devices at once (the Properties panel): one transaction for all.
        if let Some(cs) = p.devices {
            let ops = plan_many(cx.doc, cx.ids, cx.registry, &cs.0, &key, typed.as_deref())?;
            // A line of terminals changes several points of each device.
            let by_points: std::collections::BTreeSet<_> = ops.iter().filter_map(point_owner).collect();
            let n = if by_points.is_empty() { ops.len() } else { by_points.len() };
            let devices: Vec<DeviceId> = cs.0.iter().map(|c| c.device).collect();
            let message = typed
                .filter(|_| crate::panel::terminals::edge_of(&key).is_some())
                .and_then(|t| crate::panel::terminals::left_out(cx.doc, &devices, &t))
                .map(|s| s.english());
            return Ok(match n {
                0 => Outcome::answer(SetpropReply::unchanged()),
                _ => Outcome::edit(
                    "Set property",
                    ops,
                    SetpropReply::Many(ManyChanged { changed: true, count: locations::SetCount::Devices { devices: n }, message: message.clone() }),
                )
                .echo(message),
            });
        }
        let object = object?;
        let (answer, merge) = (p.conflict.map(|c| c.0), p.merge.unwrap_or(false));
        let doc = cx.doc;
        let key = p.device.map_or_else(|| Ok(key.clone()), |d| crate::connectors::key_of(doc, d, &key))?;
        // Pack re-run, bug 7: on a PLC slot with channels, `channels` is its channel count.
        let key = match object {
            ObjectRef::Device(c) => component_key(doc, c, &key),
            _ => key,
        };
        match rule_for(doc, object, &key).build {
            Build::Tag => {
                let conflict = conflict(answer, merge);
                match (conflict, object) {
                    // Merging two devices keeps the usual path (labels, contacts, connection points).
                    (Some(Conflict::Merge), ObjectRef::Device(c)) => set_device(cx, c, TAG_KEY, typed.as_deref(), true),
                    _ => set_tag(cx, object, typed.as_deref(), conflict),
                }
            }
            Build::Device(_) => match object {
                ObjectRef::Device(c) => set_device(cx, c, &key, typed.as_deref(), merge),
                _ => set_value(doc, cx.registry, object, &key, typed.as_deref()),
            },
            Build::Value(_) | Build::Aspect => set_value(doc, cx.registry, object, &key, typed.as_deref()),
            Build::Record(_) => {
                let op = plan_record(doc, object, &key, typed.as_deref())?;
                let changed = op.is_some();
                // Every way in shows what a rating read as.
                let answer = move |doc: &Document| record_answer(doc, object, &key, changed);
                // A slot's count also says how its pins are numbered.
                let ops = op.map(|op| crate::plc::channels::with_pins(doc, op)).transpose()?.unwrap_or_default();
                let out = Outcome::edit_then("Set property", ops, answer);
                Ok(if changed { out.echo_message() } else { out })
            }
            Build::Points(plan) => {
                let c = component(object).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
                let ops = plan(doc, c, &key, typed.as_deref())?;
                let changed = !ops.is_empty();
                let answer = move |doc: &Document| terminals_answer(doc, c, &key, typed.as_deref(), changed);
                Ok(Outcome::edit_then("Set property", ops, answer).echo_message())
            }
            Build::Timer => {
                let c = component(object).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
                let ops = crate::devices::commands::timer::typed(doc, cx.ids, c, &key, typed.as_deref())?;
                let changed = !ops.is_empty();
                let answer = move |doc: &Document| {
                    let value = crate::devices::timers::value(doc, c, &key);
                    SetpropReply::Value(ValueChanged { changed, value, device: changed.then_some(c), message: None })
                };
                Ok(Outcome::edit_then("Set property", ops, answer))
            }
        }
    }
}

/// The device whose connection point `op` changes.
fn point_owner(op: &Op) -> Option<DeviceId> {
    match op {
        Op::ModifyConnectionPoint { before, .. } => before.device(),
        _ => None,
    }
}

/// The answer to a line of a device's terminals: the line as it is now (none while it is Auto), and what of it was not stored.
fn terminals_answer(doc: &Document, c: DeviceId, key: &str, typed: Option<&str>, changed: bool) -> SetpropReply {
    use crate::panel::terminals;
    let edge = terminals::EDGES.iter().position(|(_, k)| *k == key);
    let line = edge.and_then(|n| terminals::lines(doc, c).into_iter().nth(n)).filter(|l| l.from == terminals::From::Typed);
    let message = typed.and_then(|t| terminals::left_out(doc, &[c], t)).map(|s| s.english());
    SetpropReply::Value(ValueChanged { changed, value: line.map(|l| l.typed()), device: changed.then_some(c), message })
}

/// A `Record` row's answer: on a device, the value now stored (and the device, when it changed),
/// as a device property's answer gives them, with what a rating read as.
fn record_answer(doc: &Document, object: ObjectRef, key: &str, changed: bool) -> SetpropReply {
    match object {
        ObjectRef::Device(c) => {
            let d = doc.devices().get(&c);
            SetpropReply::Value(ValueChanged {
                changed,
                value: d.and_then(|d| d.value(key)),
                device: changed.then_some(c),
                message: d.and_then(|d| crate::devices::ratings::echo(d, key)),
            })
        }
        _ => SetpropReply::Changed(PropChanged { changed, message: None }),
    }
}

/// A `Value` row's change on one object.
fn set_value(
    doc: &Document, registry: &ecad_model::registry::data::Registry, object: ObjectRef, key: &str, typed: Option<&str>,
) -> Result<Outcome<SetpropReply>, CmdError> {
    let done = plan_value(doc, registry, object, key, typed)?;
    let Some(op) = done.op else { return Ok(Outcome::answer(SetpropReply::unchanged())) };
    let echo = done.note.clone();
    Ok(Outcome::edit("Set property", vec![op], SetpropReply::Changed(PropChanged { changed: true, message: done.note })).echo(echo))
}

/// A device property, merging with `merge`.
fn set_device(cx: &mut Cx<'_>, c: DeviceId, key: &str, typed: Option<&str>, merge: bool) -> Result<Outcome<SetpropReply>, CmdError> {
    let value =
        |changed: bool, value: Option<String>| SetpropReply::Value(ValueChanged { changed, value, device: changed.then_some(c), message: None });
    Ok(match plan_device(cx.doc, cx.registry, cx.ids, cx.tag_high, c, key, typed, merge)? {
        DeviceSet::Unchanged(v) => Outcome::answer(value(false, v)),
        DeviceSet::Set { op, label, value: v } => Outcome::edit(label, vec![*op], value(true, v)),
        DeviceSet::Merged { ops, holder, into, before, parts } => Outcome::edit_then(format!("Merge into {into}"), ops, move |doc| {
            let message = format!("{} {parts}", merged_device_words(doc, before.as_deref(), holder, &into)).trim_end().to_string();
            SetpropReply::MergedDevice(MergedDevice { changed: true, merged: true, device: holder, tag: into, message })
        }),
    })
}

/// A value of the `tag` key of a device or cable: typed text ([`tag::enter`]), or the stored form
/// `{"state": "automatic"|"fixed"|"provisional", "tag": "-K1"}` ([`TagSlot`]), which names its own state.
///
/// # Errors
/// As [`tag::enter`] and [`tag::enter_slot`]; an object that is not a tag slot.
pub(crate) fn enter_tag_value(text: &str, style: tag::Style) -> Result<tag::Entry, CmdError> {
    if !text.trim_start().starts_with('{') {
        return Ok(tag::enter(text, style)?);
    }
    let slot: TagSlot = serde_json::from_str(text).map_err(|e| {
        CmdError::refused(format!("A tag value is text, or {{\"state\": \"automatic\"|\"fixed\"|\"provisional\", \"tag\": \"-K1\"}} ({e})."))
    })?;
    Ok(tag::enter_slot(&slot, style)?)
}

fn set_tag(cx: &mut Cx<'_>, o: ObjectRef, typed: Option<&str>, conflict: Option<Conflict>) -> Result<Outcome<SetpropReply>, CmdError> {
    cx.tag_high.catch_up(cx.ledger);
    Ok(match plan_tag(cx.doc, cx.tag_high, o, typed, conflict)? {
        TagSet::Unchanged(value) => Outcome::answer(SetpropReply::Value(ValueChanged { changed: false, value, device: None, message: None })),
        TagSet::Set { ops, value, slot } => {
            // A short tag written with the project's digits says so, rather than changing silently.
            let note = typed.and_then(|t| tag::padding_note(t, crate::defaults::print::tag_style(cx.doc)));
            Outcome::edit("Set tag", ops, SetpropReply::Tag(TagChanged { changed: true, value, tag: slot, message: note.clone() })).echo(note)
        }
        TagSet::Swapped { ops, value, other, other_value, line } => Outcome::edit(
            "Swap tags",
            ops,
            SetpropReply::Swapped(SwappedTags {
                changed: true,
                swapped: true,
                value,
                other: TagHolder::of(other),
                other_value,
                message: line.clone(),
            }),
        )
        .echo(Some(line)),
        TagSet::MergedCable { ops, into, tag, before } => Outcome::edit_then(format!("Merge into {tag}"), ops, move |doc| {
            let message = merged_cable_words(doc, before.as_deref(), &tag, into);
            SetpropReply::MergedCable(MergedCable { changed: true, merged: true, cable: into, tag, message })
        })
        .echo_message(),
        TagSet::Next { ops, value, slot, line } => {
            let reply = TagChanged { changed: true, value: Some(value), tag: slot, message: Some(line.clone()) };
            Outcome::edit("Set tag", ops, SetpropReply::Tag(reply)).echo(Some(line))
        }
    })
}

/// The `setprop` rows of each object kind, checked before [`PROP_RULES`].
pub static KIND_RULES: &[&[PropRule]] = &[devices::RULES, plc::RULES, wires::RULES];
