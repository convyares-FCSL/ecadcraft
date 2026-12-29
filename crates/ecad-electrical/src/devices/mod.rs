//! Devices and tags.
//!
//! A *device* is a component with a tag. By the concept spec a tag is an identity: the same tag
//! anywhere means the same device ([`ecad_model::naming::tag`]). A device may be drawn by several symbols
//! (a coil and its contacts), each a symbol representation; the first is its own definition's,
//! the others carry their terminal positions as connection points in their definition's local
//! frame.
//!
//! # Semantics
//! - Automatic tags: the symbol's prefix (IEC 81346 by default, see [`prefix_for`]) and the
//!   highest number that prefix has ever had in the project's history + 1 ([`TagHigh`]), so a
//!   deleted tag is not reused. Numbers are padded ([`padding`], 2 by default).
//! - A duplicate tag is never a dead end: placing with an existing tag adds the symbol to that
//!   device, and renaming a device to an existing tag merges it, when asked ([`plan_merge`]).
//! - Joining labels follow the joining rules ([`join_labels`]).
//! - Tag texts and terminal labels are derived on every draw, never stored (`texts_on_page`).
//!
//! This module builds ops and words; it commits nothing and holds no UI.

pub(crate) mod beside;
pub mod commands;
pub mod device_list;
pub mod hover;
pub mod json;
pub mod kinds;
pub mod merge;
pub mod network;
pub mod network_page;
pub mod next_symbol;
pub mod placing;
pub mod polarity;
pub mod ratings;
pub(crate) mod supply;
pub mod tags;
pub mod text_place;
pub mod texts;
pub mod traits;
pub mod type_letters;
pub(crate) mod view;
use self::{merge::*, placing::*, tags::*, texts::*};
use ecad_model::objects::fields::FieldId;
use std::collections::{BTreeMap, BTreeSet};

use crate::CmdError;
use ecad_model::Word;
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::naming::tag::{self, TAG_KEY};
use ecad_model::{
    ConnectionPoint, ConnectionPointId, Definition, DefinitionId, Device, DeviceId, Document, Form, IdAllocator, Item, ItemId, ItemKind, Ledger, Op,
    PageId, Placement, Pt, Representation, RepresentationId, Style, Subject, SymbolInstance,
};
use ecad_model::{DeviceType, Noun, PointKey, TextHAlign as HAlign, TextVAlign as VAlign};

/// The default name of the next connection point of device `c`: the smallest positive integer
/// not already used as a label among its connection points.
pub fn next_connection_point_name(doc: &Document, c: DeviceId) -> String {
    let used: BTreeSet<String> = doc.connection_points_of(c).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect();
    let mut n: u64 = 1;
    // At most one more than the labels in use: bounded by the device's connection points.
    while used.contains(&n.to_string()) && n <= used.len() as u64 {
        n += 1;
    }
    n.to_string()
}

/// Refusal of a typed connection point name.
pub const BAD_CONNECTION_POINT_NAME: &str = "Names are 1 to 64 printable characters.";

/// A typed connection point name, trimmed: 1 to [`ecad_model::MAX_POINT_LABEL`] characters, none of
/// them control or hidden characters.
pub fn valid_connection_point_name(text: &str) -> Option<ecad_model::PointLabel> {
    ecad_model::PointLabel::new(text).ok()
}

/// `text` as a connection point label, trimmed.
///
/// # Errors
/// Empty, longer than [`ecad_model::MAX_POINT_LABEL`] or holding a hidden character: refused in
/// words that name the text.
pub(crate) fn point_label(text: &str) -> Result<ecad_model::PointLabel, CmdError> {
    ecad_model::PointLabel::new(text)
        .map_err(|e| CmdError::refused(format!("The connection point name \"{}\": {e}.", ecad_model::naming::text::clip(text, 32))))
}

/// `t` as a device's stored tag: refused when it is not 1 to 40 printable
/// characters.
///
/// # Errors
/// [`tag::BAD_TAG`]'s words.
pub(crate) fn stored_tag(t: &str) -> Result<tag::Tag, CmdError> {
    tag::Tag::new(t).map_err(|_| CmdError::refused(tag::BAD_TAG))
}

/// `device` with the tag `given` and its state.
///
/// # Errors
/// [`tag::BAD_TAG`].
pub fn with_given(device: ecad_model::Device, given: &tag::Given) -> Result<ecad_model::Device, CmdError> {
    Ok(ecad_model::Device { tag: tag::TagSlot::new(Some(stored_tag(&given.text)?), given.state), ..device })
}

/// A new device's description from a symbol's or default's name: `None` when the name is not a
/// valid description (blank, too long, a hidden character).
pub fn description_of(name: &str) -> Option<ecad_model::objects::devices::Description> {
    ecad_model::objects::devices::Description::new(name).ok()
}

/// Device `id` as the planned `ops` (not committed) leave it on `doc`: created, modified or
/// deleted there, or its properties set; `None` when it does not exist.
pub(crate) fn planned_device(doc: &Document, ops: &[Op], id: DeviceId) -> Option<Device> {
    planned_device_on(doc, &[], ops, id)
}

/// [`planned_device`] after `base` and then `ops`.
fn planned_device_on(doc: &Document, base: &[Op], ops: &[Op], id: DeviceId) -> Option<Device> {
    let mut d = doc.devices().get(&id).cloned();
    for op in base.iter().chain(ops) {
        match op {
            Op::CreateDevice { id: x, device } | Op::ModifyDevice { id: x, after: device, .. } if *x == id => d = Some(device.clone()),
            Op::DeleteDevice { id: x, .. } if *x == id => d = None,
            // Another symbol for the device (a slot's body placed after its channel cells).
            Op::SetDeviceDefinition { id: x, after, .. } if *x == id => {
                if let Some(d) = d.as_mut() {
                    d.definition = *after;
                }
            }
            Op::SetProperty { object: ecad_model::ObjectRef::Device(x), key, after, .. } if *x == id => {
                if let Some(d) = d.as_mut() {
                    match after {
                        Some(v) => d.properties.insert(key.clone(), v.clone()),
                        None => d.properties.remove(key),
                    };
                }
            }
            _ => {}
        }
    }
    d
}

/// Change device `id`'s typed fields with `f` within the planned `ops` (one
/// `ModifyDevice` records the whole device): folded into the `CreateDevice` or `ModifyDevice` of
/// it already in `ops` when no property op on it follows that one, else a new `ModifyDevice`.
/// Returns whether anything changed (`false` also when the device does not exist).
pub(crate) fn edit_planned(doc: &Document, ops: &mut Vec<Op>, id: DeviceId, f: impl FnOnce(&mut Device)) -> bool {
    edit_planned_on(doc, &[], ops, id, f)
}

/// [`edit_planned`] for ops that will follow `base` (planned by the caller, such as the ops
/// creating the device): the device is read after `base`, and only `ops` are changed.
pub(crate) fn edit_planned_on(doc: &Document, base: &[Op], ops: &mut Vec<Op>, id: DeviceId, f: impl FnOnce(&mut Device)) -> bool {
    let Some(before) = planned_device_on(doc, base, ops, id) else { return false };
    let mut after = before.clone();
    f(&mut after);
    if after == before {
        return false;
    }
    let touches = |op: &Op| match op {
        Op::CreateDevice { id: x, .. } | Op::ModifyDevice { id: x, .. } | Op::DeleteDevice { id: x, .. } => *x == id,
        Op::SetProperty { object: ecad_model::ObjectRef::Device(x), .. } => *x == id,
        _ => false,
    };
    match ops.iter_mut().rev().find(|op| touches(op)) {
        Some(Op::CreateDevice { device, .. } | Op::ModifyDevice { after: device, .. }) => *device = after,
        _ => ops.push(Op::ModifyDevice { id, before, after }),
    }
    true
}
/// Device `c`, which has no symbol of its own and is on no page, as the device its first symbol makes it: that symbol's
/// definition and the type it declares. `None` for any other device.
pub(crate) fn first_symbol(doc: &Document, c: DeviceId, definition: DefinitionId, declared: &DeviceType) -> Option<Op> {
    let before = doc.devices().get(&c)?;
    if before.definition.is_some()
        || before.device_type != DeviceType::General
        || doc.representations_of(ecad_model::Subject::Device(c)).next().is_some()
    {
        return None;
    }
    let after = Device { definition: Some(definition), device_type: declared.clone(), ..before.clone() };
    Some(Op::ModifyDevice { id: c, before: before.clone(), after })
}

/// After device `c`'s symbol is swapped for `definition` (a `SetDeviceDefinition` already in the
/// plan), the op giving it the type that symbol declares: `None` while the group
/// stays, so the data the device has is kept. A device that stops being a terminal strip loses its pitch.
///
/// # Semantics
/// `device` is the device as it is before the swap; the op's `before` is it with the new
/// definition, so it goes straight after the `SetDeviceDefinition`.
pub fn retype(c: DeviceId, device: &Device, definition: DefinitionId, declared: &DeviceType) -> Option<Op> {
    if device.device_type.group() == declared.group() {
        return None;
    }
    let before = Device { definition: Some(definition), ..device.clone() };
    let mut after = Device { device_type: declared.clone(), ..before.clone() };
    // Only a terminal strip has a pitch.
    if !matches!(declared, DeviceType::TerminalStrip(_)) {
        after.datasheet.pitch = None;
    }
    Some(Op::ModifyDevice { id: c, before, after })
}

use crate::symbols::{self, Kind, Starter, StarterKey as K};
use ecad_model::look::Look;

/// Reserved layer of tag texts and terminal labels.
pub const TAG_LAYER: &str = "ECAD-TAGS";
/// `ecad.provisional`: ACI 30, orange, for provisional tags and wire numbers.
pub const PROVISIONAL_ACI: u8 = 30;
/// Most letters in a tag prefix a project may set.
pub const MAX_PREFIX_LETTERS: usize = ecad_model::naming::prefix::MAX_PREFIX_LETTERS;
/// Refusal of an edit of a derived tag text or terminal label.
pub const TAG_DERIVED: &str = "The tag text is derived: change the tag with Device Properties, or move it with Move Text.";
/// Most characters in a property value.
pub const MAX_PROPERTY_CHARS: usize = 200;
/// Most devices a JSON list returns.
pub const MAX_LISTED: usize = 500;

/// The device properties, as stored and as shown.
pub const PROPERTIES: [(&str, &str); 6] = [
    ("tag", "Tag"),
    ("description", "Description"),
    ("manufacturer", FieldId::PartMaker.label()),
    ("manufacturer_part_no", FieldId::ManufacturerPartNo.label()),
    ("location", "Location"),
    ("function", "Function"),
];

/// How many digits this project pads tag numbers to (its `tag_padding` setting, at most
/// [`ecad_model::naming::tag::MAX_PADDING`]).
pub fn padding(doc: &Document) -> u8 {
    doc.settings().tag_padding().min(tag::MAX_PADDING)
}

/// A prefix as a project may set it: 1 to [`MAX_PREFIX_LETTERS`] ASCII letters, with or without a
/// leading `-`; stored in upper case without the `-`.
pub(crate) fn valid_prefix(text: &str) -> Option<String> {
    ecad_model::naming::prefix::TagPrefix::typed(text).map(|p| p.to_string())
}

/// Set (with `None` remove) the project's prefix of symbol `of` in `s`: a
/// starter's own built-in prefix, or text that is not a prefix, is stored as none.
pub(crate) fn set_symbol_prefix(s: &mut ecad_model::ProjectSettings, of: ecad_model::naming::prefix::SymbolId, prefix: Option<&str>) {
    let builtin = crate::symbols::catalogue::by_symbol(of).map(|x| x.prefix());
    match prefix.and_then(ecad_model::naming::prefix::TagPrefix::typed) {
        Some(p) if builtin != Some(p.as_str()) => {
            s.tag_prefixes.insert(of, p);
        }
        Some(_) | None => {
            s.tag_prefixes.remove(&of);
        }
    }
}

/// Set (with `None` remove) the prefix of the starter a word names, as [`set_symbol_prefix`]
/// stores it under the starter's identity. A word no starter has changes nothing: the commands
/// that call this resolve the word through the catalogue and refuse an unknown one first.
pub(crate) fn set_starter_prefix(s: &mut ecad_model::ProjectSettings, word: &str, prefix: Option<&str>) {
    if let Some(starter) = crate::symbols::catalogue::by_key(word) {
        set_symbol_prefix(s, starter.symbol(), prefix);
    }
}

/// The project's own prefix of the starter a word names, if it set one.
pub(crate) fn starter_prefix<'a>(s: &'a ecad_model::ProjectSettings, word: &str) -> Option<&'a ecad_model::naming::prefix::TagPrefix> {
    crate::symbols::catalogue::by_key(word).and_then(|x| s.prefix_of(x.symbol()))
}

/// The tag prefix a new device of symbol `s` gets in this project (letters, without `-`): the
/// project's own (`tag_prefixes`), else the built-in IEC 81346 default. A value a hostile file
/// stored that is not a valid prefix is ignored.
pub fn prefix_for(doc: &Document, s: &Starter) -> String {
    // A slot's terminal has no prefix of its own: a slot it begins is tagged as any slot is.
    let key = if s.kind == crate::symbols::Kind::SlotTerminal { crate::symbols::StarterKey::Plcdi } else { s.key };
    crate::defaults::symbols::prefix(doc, key)
}
