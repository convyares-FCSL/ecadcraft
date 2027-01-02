//! The rules of the BOM commands: which devices `partline` writes to and
//! the lines it adds, sets or removes; the item `bomitem` adds, edits or deletes; the part
//! field `partfield` writes everywhere. The part line, item and part rules themselves are [`crate::reports::bom`];
//! they are generic commands ([`crate::commands::run::Generic`]), so the engine's runner commits the
//! ops and answers in JSON.

use crate::reports::commands::parts::web_address;
use ecad_model::objects::parts::{DATASHEET, LINK};
use std::collections::BTreeMap;

use ecad_model::objects::bom::{BomRowId, MAX_ORDER};
use ecad_model::objects::loose_part::{ItemUnit, LoosePart, Qty};
use ecad_model::objects::parts::{MAX_PART_DESCRIPTION, PartDescription};
use ecad_model::{DeviceId, Document, FunctionId, IdAllocator, LocationId, LoosePartId, ObjectRef, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Bounded, OrNull, Said, TextOrNumber, Words, nullable};
use crate::commands::names::DeviceOrHalf;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome, Pages};
use crate::defaults::bom::{CablesOnBom, WiresOnBom};
use crate::error::CmdError;
use crate::locations::designations::{Aspect, Pending};
use crate::reports::bom::*;
use crate::reports::commands::item_order::follow;
use crate::reports::repeats::Repeats;
use crate::reports::{BomRow, same_text};
use ecad_model::Word;
use ecad_model::naming::text::TextError;
use ecad_model::registry::Level;

// ---------------------------------------------------------------------------------------------
// partline

/// The fields of one part line given (`None` clears a field).
pub(crate) type LineFields = Vec<(Field, Option<String>)>;

/// The refusal for a field a part line does not take there.
pub(crate) fn not_a_line_field(word: &str) -> CmdError {
    CmdError::refused(format!("`{word}` is not a part line field. Use {}.", field_words()))
}

/// What `partline` does to each device named.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PartlineChange {
    /// Add these lines (as a kit, when named).
    Add { lines: Vec<LineFields>, kit: Option<String> },
    /// Set fields of line `line`, or remove it.
    Edit { line: Option<u64>, remove: bool, set: Option<LineFields> },
}

/// What `partline` records and says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PartlinePlan {
    /// Empty when nothing changes.
    pub ops: Vec<Op>,
    /// Each device and the lines written.
    pub rows: Vec<(DeviceId, Vec<u8>)>,
    pub label: String,
    pub message: String,
}

/// A device and the part lines a `partline` call wrote on it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PartlineDevice {
    /// The device or strip.
    pub device: DeviceId,
    /// The lines written (their numbers; 0 is the main part).
    pub lines: Vec<u8>,
    /// The part type of each of those lines that has one, by line number (`{"2": "contact_block"}`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub types: BTreeMap<u8, String>,
}

/// What `partline` answers: one device's row when it changed one, else the devices.
///
/// The two shapes keep the keys agents have always read, so they are told apart by `device`, not by a
/// tag: untagged, and `One` is tried first.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum PartlineReply {
    /// One device changed.
    One {
        /// The device or strip.
        device: DeviceId,
        /// The lines written.
        lines: Vec<u8>,
        /// The part type of each of those lines that has one, by line number (`{"2": "contact_block"}`).
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        types: BTreeMap<u8, String>,
        /// Always true.
        changed: bool,
        /// What was done, in words.
        message: String,
    },
    /// Several devices changed, or nothing did.
    Several {
        /// Each device and its lines.
        devices: Vec<PartlineDevice>,
        /// Whether anything changed.
        changed: bool,
        /// What was done, in words (absent when nothing changed).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
}

impl Reply for PartlineReply {}

/// What `partline` answers for each device and the lines written (`rows`): with no `message` nothing
/// changed; else one device's row, or the devices for several, with the message.
pub(crate) fn partline_reply(doc: &Document, rows: &[(DeviceId, Vec<u8>)], message: Option<&str>) -> PartlineReply {
    let types = |c: &DeviceId, ns: &[u8]| {
        let accessories = doc.devices().get(c).map(|d| d.accessories.as_slice()).unwrap_or_default();
        let typed = |n: &u8| {
            let t = accessories.get(usize::from(*n).checked_sub(1)?)?.part_type.as_ref()?;
            Some((*n, crate::styles::parttype::shown(doc, t)?.to_string()))
        };
        ns.iter().filter_map(typed).collect()
    };
    let devices: Vec<PartlineDevice> = rows.iter().map(|(c, ns)| PartlineDevice { device: *c, lines: ns.clone(), types: types(c, ns) }).collect();
    match (message, devices.as_slice()) {
        (None, _) => PartlineReply::Several { devices, changed: false, message: None },
        (Some(m), [one]) => {
            PartlineReply::One { device: one.device, lines: one.lines.clone(), types: one.types.clone(), changed: true, message: m.to_string() }
        }
        (Some(m), _) => PartlineReply::Several { devices, changed: true, message: Some(m.to_string()) },
    }
}

/// The devices a `partline` call names: `devices` when given, else `device`; each one a
/// device or strip.
///
/// # Errors
/// None named, an empty list, no such component, or one that takes no part lines.
pub(crate) fn partline_targets(
    doc: &Document, component: Option<DeviceOrHalf>, devices: Option<Vec<DeviceOrHalf>>,
) -> Result<Vec<DeviceOrHalf>, CmdError> {
    let cs = match (devices, component) {
        (Some(cs), _) => cs,
        (None, Some(c)) => vec![c],
        (None, None) => return Err(CmdError::input("`device` or `devices` (hex id) is required")),
    };
    if cs.is_empty() {
        return Err(CmdError::input("`devices` is empty"));
    }
    for DeviceOrHalf { device: c, .. } in &cs {
        if !doc.devices().contains_key(c) {
            return Err(CmdError::not_found("component", format!("No component {}.", c.hex())));
        }
        if !takes_lines(doc, *c) {
            return Err(CmdError::refused(PARTLINE_FOR_DEVICES));
        }
    }
    Ok(cs)
}

/// `partline {device | devices, add | line + set | line + remove}`: the ops on every
/// device named, in one transaction. A line added to a connector's half is that half's.
///
/// # Errors
/// [`partline_targets`]'s refusals, a line that does not read, a device with no room or without
/// that line.
pub(crate) fn plan_partline(
    keyed: &crate::reports::accessories::Keyed<'_>, cs: &[DeviceOrHalf], change: PartlineChange,
) -> Result<PartlinePlan, CmdError> {
    let doc = keyed.doc;
    let mut ops = Vec::new();
    let mut rows = Vec::new();
    let no_component = || CmdError::NotFound(ecad_model::Noun::Device);
    let (label, message) = match change {
        PartlineChange::Add { lines, kit } => {
            let kit = match kit {
                None => None,
                Some(k) => plain("kit", Some(&k), MAX_KIT_CHARS)?,
            };
            if lines.is_empty() {
                return Err(CmdError::input("`add` names no line"));
            }
            if lines.len() > MAX_ADD_LINES {
                return Err(CmdError::refused(format!("At most {MAX_ADD_LINES} lines per call.")));
            }
            if let Some((f, _)) = lines.iter().flatten().find(|(f, _)| *f == Field::Kit) {
                return Err(not_a_line_field(f.word()));
            }
            let lines: Vec<LineFields> = lines.into_iter().map(sorted).collect();
            // The lines used, per device: both halves of a connector may be named.
            let mut lines_of: BTreeMap<DeviceId, _> = BTreeMap::new();
            for of in cs {
                let c = &of.device;
                let props = keyed.device(*c).map(|x| &x.properties).ok_or_else(no_component)?;
                let used = lines_of.entry(*c).or_insert_with(|| used_lines(props));
                let mut ns = Vec::new();
                for fields in &lines {
                    let n = next_line(used).ok_or_else(|| {
                        CmdError::refused(format!("{} has {MAX_LINES} part lines; remove one first.", crate::devices::tags::tag_words(doc, *c)))
                    })?;
                    used.insert(n);
                    let mut fields = fields.clone();
                    if let Some(k) = &kit {
                        fields.push((Field::Kit, Some(k.clone())));
                    }
                    if fields.iter().all(|(_, v)| v.as_deref().is_none_or(|t| t.trim().is_empty())) {
                        return Err(CmdError::refused("A part line needs at least one field: manufacturer_part_no, manufacturer or description."));
                    }
                    if let Some(half) = of.half.map(crate::symbols::Side::from) {
                        let letter = half.letter().map(String::from);
                        match fields.iter().find(|(f, _)| *f == Field::Half) {
                            Some((_, Some(said))) if !said.trim().eq_ignore_ascii_case(letter.as_deref().unwrap_or_default()) => {
                                let tag = crate::connectors::half_tag(doc, *c, half);
                                return Err(CmdError::refused(format!("{tag} is the {} half: leave the line's `half` out.", half.word())));
                            }
                            Some((_, Some(_))) => {}
                            _ => {
                                fields.retain(|(f, _)| *f != Field::Half);
                                fields.push((Field::Half, letter));
                            }
                        }
                    }
                    ops.extend(line_ops(keyed, *c, n, &fields)?);
                    ns.push(n);
                }
                rows.push((*c, ns));
            }
            let lines_words = if lines.len() == 1 { "a part line".to_string() } else { format!("{} part lines", lines.len()) };
            let to = match cs {
                [one] => one.words(doc),
                _ => format!("{} devices", cs.len()),
            };
            match (&kit, lines.len()) {
                (Some(k), _) => (format!("Add kit {k}"), format!("Added kit {k} ({lines_words}) to {to}.")),
                (None, 1) => ("Add part line".to_string(), format!("Added {lines_words} to {to}.")),
                (None, _) => ("Add part lines".to_string(), format!("Added {lines_words} to {to}.")),
            }
        }
        PartlineChange::Edit { line, remove, set } => {
            let n = line.and_then(|n| u8::try_from(n).ok()).filter(|n| (1..=MAX_LINES).contains(n));
            let n = n.ok_or_else(|| CmdError::input(format!("`line` (1 to {MAX_LINES}) is required with `set` or `remove`, or give `add`")))?;
            let set = set.map(sorted);
            for c in &whole(cs) {
                let props = keyed.device(*c).map(|x| &x.properties).ok_or_else(no_component)?;
                if !used_lines(props).contains(&n) {
                    return Err(CmdError::refused(format!("{} has no part line {n}.", crate::devices::tags::tag_words(doc, *c))));
                }
                if remove {
                    let prefix = format!("{PART_PREFIX}{n}.");
                    for (k, v) in props.range(prefix.clone()..).take_while(|(k, _)| k.starts_with(&prefix)) {
                        ops.push(Op::SetProperty { object: ObjectRef::Device(*c), key: k.clone(), before: Some(v.clone()), after: None });
                    }
                } else if let Some(fields) = &set {
                    ops.extend(line_ops(keyed, *c, n, fields)?);
                } else {
                    return Err(CmdError::input("Give `add`, `set` or `remove: true`."));
                }
                rows.push((*c, vec![n]));
            }
            if remove {
                ("Remove part line".to_string(), format!("Removed part line {n}."))
            } else {
                ("Edit part line".to_string(), format!("Edited part line {n}."))
            }
        }
    };
    Ok(PartlinePlan { ops, rows, label, message })
}

/// The devices of `cs`, each once: a line is found by its number on the whole connector.
fn whole(cs: &[DeviceOrHalf]) -> Vec<DeviceId> {
    let mut seen = std::collections::BTreeSet::new();
    cs.iter().map(|c| c.device).filter(|c| seen.insert(*c)).collect()
}

/// A line's fields in field order: unit before qty, so the qty is checked against the line's new
/// unit.
fn sorted(mut fields: LineFields) -> LineFields {
    fields.sort_by_key(|(f, _)| *f);
    fields
}

// ---------------------------------------------------------------------------------------------
// bomitem

/// The item fields `bomitem` takes, in the order they are checked (unit before qty).
pub(crate) const ITEM_FIELDS: [&str; 15] = [
    "tag",
    "description",
    "unit",
    "qty",
    "location",
    "function",
    "manufacturer_part_no",
    "manufacturer",
    SUPPLIER_PART_NO_KEY,
    "supplier",
    "datasheet",
    "link",
    "pack_size",
    "on_bom",
    "stock_length",
];

/// The item fields given (`None` clears a field).
pub(crate) type ItemFields = BTreeMap<&'static str, Option<String>>;

/// The refusal for a parameter that is not an item field (an add without `item`).
pub(crate) fn not_an_item_field(word: &str) -> CmdError {
    CmdError::refused(format!("`{word}` is not an item field. Use {} or user.", ITEM_FIELDS.join(", ")))
}

/// What `bomitem` does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ItemChange {
    /// Add an item with these fields and user fields.
    Add { fields: ItemFields, user: crate::user_fields::Given },
    /// Delete item `item`, or set its fields.
    Edit { item: LoosePartId, delete: bool, set: Option<ItemFields>, user: crate::user_fields::Given },
}

/// What `bomitem` records and says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ItemPlan {
    /// Empty when nothing changes.
    pub ops: Vec<Op>,
    pub item: LoosePartId,
    pub label: &'static str,
    /// What happened, in words (none when nothing changes).
    pub message: Option<String>,
}

/// The refusal for a text value of an item field (`key`, at most `max` characters).
fn text_refusal(key: &str, max: usize, e: TextError) -> CmdError {
    CmdError::refused(match e {
        TextError::TooLong { .. } => format!("`{key}` can be at most {max} characters."),
        TextError::Hidden { .. } | TextError::Lines => format!("`{key}` is one line with no control or hidden characters."),
        TextError::Empty => format!("`{key}` is empty."),
    })
}

/// A part text (part number, manufacturer, supplier part number): `None` clears it.
fn part_text(key: &str, t: Option<&str>) -> Result<Option<ecad_model::objects::devices::PartText>, CmdError> {
    t.map(|t| ecad_model::objects::devices::PartText::new(t).map_err(|e| text_refusal(key, MAX_ARTICLE_CHARS, e))).transpose()
}

/// Item `p` with `fields` written, each checked, in [`ITEM_FIELDS`] order (unit before qty). A
/// typed location adds its entry to the project's list (`ops`).
fn with_fields(doc: &Document, ids: &mut IdAllocator, mut p: LoosePart, fields: &ItemFields, ops: &mut Vec<Op>) -> Result<LoosePart, CmdError> {
    let mut pending = Pending::default();
    for key in ITEM_FIELDS {
        let Some(v) = fields.get(key) else { continue };
        let t = v.as_deref().map(str::trim).filter(|t| !t.is_empty());
        match key {
            // Written as a device's tag is; blank clears it.
            "tag" => {
                let style = crate::defaults::print::tag_style(doc);
                let tag = t.map(|t| ecad_model::naming::tag::normalise(t, style)).transpose().map_err(|e| CmdError::refused(e.to_string()))?;
                p.tag = tag.and_then(|t| t.parse().ok());
            }
            // Blank clears it: an item's identity is its id (a missing description is a Checks row).
            "description" => {
                p.part.description = t.map(|t| PartDescription::new(t).map_err(|e| text_refusal(key, MAX_PART_DESCRIPTION, e))).transpose()?;
            }
            UNIT_KEY => p.part.unit = Some(if parse_unit(t.unwrap_or(""))? { ItemUnit::Metres } else { ItemUnit::Each }),
            QTY_KEY => p.part.qty = Some(t.map_or(Ok(Qty::ONE), |t| parse_qty(t, p.unit() == ItemUnit::Metres).map(|q| Qty(q.0)))?),
            // An item's location is an entry of the project's list.
            "location" => {
                p.location = match t {
                    Some(t) => {
                        let k = pending.store(doc, ids, Aspect::Location, t, ops)?;
                        Some(crate::locations::designations::raw(&k).map(LocationId).ok_or(CmdError::refused("That location is not in the list."))?)
                    }
                    None => None,
                }
            }
            // What it is for, an entry of the project's function list.
            "function" => {
                p.function = match t {
                    Some(t) => {
                        let k = pending.store(doc, ids, Aspect::Function, t, ops)?;
                        Some(crate::locations::designations::raw(&k).map(FunctionId).ok_or(CmdError::refused("That function is not in the list."))?)
                    }
                    None => None,
                }
            }
            "pack_size" => p.part.pack_size = crate::reports::bom::parse_packs(t.unwrap_or_default())?,
            "on_bom" => p.part.on_bom = t.map(crate::reports::bom::parse_on_bom).transpose()?,
            "stock_length" => p.part.stock_length = t.map(crate::reports::bom::parse_stock_length).transpose()?.map(|l| Qty(l.0)),
            "manufacturer" => p.part.manufacturer = part_text(key, t)?,
            "manufacturer_part_no" => p.part.manufacturer_part_no = part_text(key, t)?,
            "supplier" => p.part.supplier = part_text(key, t)?,
            "datasheet" => p.part.datasheet = web_address(DATASHEET, t)?,
            "link" => p.part.link = web_address(LINK, t)?,
            _ => p.part.supplier_part_no = part_text(key, t)?,
        }
    }
    if p.unit() == ItemUnit::Each && !p.qty().whole() {
        return Err(CmdError::refused(format!("The quantity is {}: a count of pieces is whole. Set a whole quantity first.", p.qty())));
    }
    if fields.get("stock_length").is_some_and(Option::is_some) && p.part.stock_length.is_some() && p.unit() == ItemUnit::Each {
        return Err(CmdError::refused(crate::reports::bom::STOCK_NEEDS_METRES));
    }
    Ok(p)
}

/// `bomitem {description, …}` / `{item, set}` / `{item, delete}`: an item (a loose part, design
/// added, edited or deleted (one transaction). A typed location or function adds its entry to the
/// project's list.
///
/// # Errors
/// Not an item, no description, a value that does not read, or a project full of items.
pub(crate) fn plan_bomitem(doc: &Document, ids: &mut IdAllocator, change: ItemChange) -> Result<ItemPlan, CmdError> {
    match change {
        ItemChange::Edit { item, delete, set, user } => {
            let part = doc.loose_parts().get(&item).ok_or_else(|| CmdError::refused(format!("{} is not an item.", item.hex())))?;
            if delete {
                let words = item_words(doc, part);
                let ops = vec![Op::DeleteLoosePart { id: item, part: part.clone() }];
                return Ok(ItemPlan { ops, item, label: "Delete item", message: Some(format!("Deleted item {words}.")) });
            }
            let fields = set.ok_or(CmdError::input("Give `set: {field: value}` or `delete: true` with `item`."))?;
            let mut ops = Vec::new();
            let mut after = with_fields(doc, ids, part.clone(), &fields, &mut ops)?;
            crate::user_fields::set_all(doc, ecad_model::objects::fields::Object::Item, &mut after.user, &user)?;
            if after != *part {
                ops.push(Op::ModifyLoosePart { id: item, before: part.clone(), after });
            }
            let message = (!ops.is_empty()).then(|| "Edited the item.".to_string());
            Ok(ItemPlan { ops, item, label: "Edit item", message })
        }
        ItemChange::Add { fields, user } => {
            let items = doc.loose_parts().len();
            if items >= MAX_ITEMS {
                return Err(CmdError::refused(format!("This project has {items} items, the most a project holds.")));
            }
            let mut part = LoosePart {
                tag: None,
                part: ecad_model::objects::parts::PartLine { qty: Some(Qty::ONE), unit: Some(ItemUnit::Each), ..Default::default() },
                location: None,
                function: None,
                user: Default::default(),
            };
            if item_unit_metres(doc) {
                part.part.unit = Some(ItemUnit::Metres);
            }
            let mut ops = Vec::new();
            let mut part = with_fields(doc, ids, part, &fields, &mut ops)?;
            crate::user_fields::set_all(doc, ecad_model::objects::fields::Object::Item, &mut part.user, &user)?;
            let words = item_words(doc, &part);
            let item: LoosePartId = ids.fresh();
            ops.push(Op::CreateLoosePart { id: item, part });
            Ok(ItemPlan { ops, item, label: "Add item", message: Some(format!("Added item {words}.")) })
        }
    }
}

// ---------------------------------------------------------------------------------------------
// partfield

/// What `partfield` records and says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PartFieldPlan {
    /// Empty when the part already has that value everywhere.
    pub ops: Vec<Op>,
    /// How many places the part is used in.
    pub parts: usize,
    pub message: String,
}

/// What a change of a part writes on each of its lines.
#[derive(Clone, Copy)]
enum Edit<'a> {
    /// One field, as typed (`None` clears it).
    Field(PartField, Option<&'a str>),
    /// How a part counted in metres, or in pieces, is bought.
    Bought(Buying<'a>),
}

/// How a part is bought.
#[derive(Clone, Copy)]
struct Buying<'a> {
    /// What it is counted in now. A line of the part counted in the other is another row of the BOM and stays as it is.
    from_metres: bool,
    metres: bool,
    /// The sizes of its packs; none when it is not bought by the pack.
    packs: Option<&'a str>,
}

impl Edit<'_> {
    /// Writes it on `line`; `fixed`: what the line is of says what it is counted in.
    fn put(self, line: &mut ecad_model::objects::parts::PartLine, fixed: bool) -> Result<(), CmdError> {
        let b = match self {
            Edit::Field(field, value) => return put(line, field, value),
            Edit::Bought(b) => b,
        };
        if b.metres != b.from_metres && fixed {
            let words = if b.from_metres { "in metres" } else { "in pieces" };
            return Err(CmdError::refused(format!("{} is counted {words} by what it is.", line.manufacturer_part_no().unwrap_or("The part"))));
        }
        if !fixed && (line.counted_in() == ItemUnit::Metres) != b.from_metres {
            return Ok(());
        }
        if b.metres != b.from_metres {
            if !b.metres && !line.count().whole() {
                return Err(CmdError::refused(format!("The quantity is {}: a count of pieces is whole. Set a whole quantity first.", line.count())));
            }
            line.unit = Some(if b.metres { ItemUnit::Metres } else { ItemUnit::Each });
            if !b.metres {
                line.stock_length = None;
            }
        }
        line.pack_size = b.packs.map(parse_packs).transpose()?.unwrap_or_default();
        Ok(())
    }
}

/// Field `field` of `line` as typed (`None` clears it).
fn put(line: &mut ecad_model::objects::parts::PartLine, field: PartField, value: Option<&str>) -> Result<(), CmdError> {
    let key = field.word();
    match field {
        PartField::Manufacturer => line.manufacturer = part_text(key, value)?,
        PartField::ManufacturerPartNo => line.manufacturer_part_no = part_text(key, value)?,
        PartField::Supplier => line.supplier = part_text(key, value)?,
        PartField::SupplierPartNo => line.supplier_part_no = part_text(key, value)?,
        PartField::Description => {
            line.description = value.map(|t| PartDescription::new(t).map_err(|e| text_refusal(key, MAX_PART_DESCRIPTION, e))).transpose()?;
        }
        PartField::Datasheet => line.datasheet = web_address(DATASHEET, value)?,
        PartField::Link => line.link = web_address(LINK, value)?,
        PartField::PackSize => line.pack_size = value.map(parse_packs).transpose()?.unwrap_or_default(),
    }
    Ok(())
}

/// `partfield {manufacturer_part_no, manufacturer?, field, value}`: one field of a part, written wherever the part is used,
/// in one transaction (`None` clears it).
///
/// # Errors
/// No part number, a value the field does not take, no such part, or too many.
pub(crate) fn plan_partfield(
    keyed: &crate::reports::accessories::Keyed<'_>, manufacturer_part_no: &str, manufacturer: Option<&str>, field: PartField, value: Option<&str>,
) -> Result<PartFieldPlan, CmdError> {
    use ecad_model::objects::parts::PartLine;
    let pn = Some(manufacturer_part_no.trim()).filter(|t| !t.is_empty()).ok_or(CmdError::input("`manufacturer_part_no` is required"))?;
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    put(&mut PartLine::default(), field, value)?;
    let places = part_places(keyed, pn, manufacturer.map(str::trim));
    if places.is_empty() {
        return Err(CmdError::not_found("part", format!("No part {pn} in this project.")));
    }
    if places.len() > MAX_COMPONENTS * 4 {
        return Err(CmdError::refused(format!("{pn} is used {} times; at most {} per call.", places.len(), MAX_COMPONENTS * 4)));
    }
    let mut counts: Vec<([&str; 2], usize)> = Vec::new();
    for t in &places {
        match counts.iter_mut().find(|(what, _)| *what == t.what()) {
            Some((_, n)) => *n += 1,
            None => counts.push((t.what(), 1)),
        }
    }
    let ops = write_places(keyed, &[(places.as_slice(), Edit::Field(field, value))])?;
    let used = |([one, many], n): &([&str; 2], usize)| format!("{n} {}", if *n == 1 { one } else { many });
    let used = counts.iter().map(used).collect::<Vec<_>>().join(", ");
    let (n, name) = (places.len(), field.label());
    let s = if n == 1 { "" } else { "s" };
    let message = match value {
        Some(v) => format!("Set {name} {v} on {n} part{s} ({used})."),
        None => format!("Cleared the {name} of {n} part{s} ({used})."),
    };
    Ok(PartFieldPlan { ops, parts: n, message })
}

/// Each edit written on each of its places; no two edits have a place in common.
fn write_places(keyed: &crate::reports::accessories::Keyed<'_>, edits: &[(&[PartPlace<'_>], Edit<'_>)]) -> Result<Vec<Op>, CmdError> {
    use crate::terminal_strips::parts::{Owner as StripOwner, Slot, own, put_all, set_ops};
    use ecad_model::objects::parts::PartLine;
    let doc = keyed.doc;
    let mut ops = Vec::new();
    // The project's defaults change in one op; a device's own part, a connector's halves and a strip's slots in one per
    // device, planned on the device as `keyed` has it, so its part lines stay.
    let mut defaults: Vec<(Slot<'_>, PartLine)> = Vec::new();
    let mut devices: BTreeMap<DeviceId, ecad_model::Device> = BTreeMap::new();
    for (t, edit) in edits.iter().flat_map(|(places, edit)| places.iter().map(move |t| (t, *edit))) {
        match t {
            PartPlace::Main(c) => {
                let Some(d) = keyed.device(*c) else { continue };
                if let Some(m) = devices.entry(*c).or_insert_with(|| d.clone()).main.as_deref_mut() {
                    edit.put(m, false)?;
                }
            }
            PartPlace::Half(c, plug) => {
                let Some(d) = keyed.device(*c) else { continue };
                if let ecad_model::DeviceType::Connector(x) = &mut devices.entry(*c).or_insert_with(|| d.clone()).device_type {
                    edit.put(x.half_mut(*plug), true)?;
                }
            }
            PartPlace::Line(c, n) => {
                let fields = match edit {
                    Edit::Field(field, value) => vec![(field.of_line(), value.map(str::to_string))],
                    Edit::Bought(b) => {
                        let unit = keyed.device(*c).and_then(|x| x.properties.get(&part_key(*n, Field::Unit)));
                        if unit.is_some_and(|u| u == crate::reports::bom::METRES) != b.from_metres {
                            continue;
                        }
                        let is = unit.cloned();
                        let counted = if b.metres { crate::reports::bom::METRES } else { crate::reports::bom::EACH };
                        // One that says no unit keeps saying none while it stays in pieces.
                        let unit = (Field::Unit, if b.metres == b.from_metres { is } else { Some(counted.to_string()) });
                        let stock = (!b.metres).then_some((Field::StockLength, None));
                        [unit, (Field::PackSize, b.packs.map(str::to_string))].into_iter().chain(stock).collect()
                    }
                };
                ops.extend(line_ops(keyed, *c, *n, &fields)?);
            }
            PartPlace::Strip(owner, slot) => {
                let mut line = own(doc, *owner, slot);
                edit.put(&mut line, true)?;
                match owner {
                    StripOwner::Project => defaults.push((slot.clone(), line)),
                    StripOwner::Strip(c) => {
                        let Some(d) = keyed.device(*c) else { continue };
                        put_all(doc, *c, devices.entry(*c).or_insert_with(|| d.clone()), vec![(slot.clone(), line)])?;
                    }
                }
            }
            PartPlace::Item(id) => {
                let Some(before) = doc.loose_parts().get(id) else { continue };
                let mut after = before.clone();
                edit.put(&mut after.part, false)?;
                ops.extend((after != *before).then(|| Op::ModifyLoosePart { id: *id, before: before.clone(), after }));
            }
            PartPlace::Enclosure(id) => {
                let Some(before) = doc.enclosures().get(id) else { continue };
                let mut after = before.clone();
                edit.put(&mut after.part, true)?;
                ops.extend((after != *before).then(|| Op::ModifyEnclosure { id: *id, before: before.clone(), after }));
            }
            PartPlace::PanelItem(id) => {
                let Some(before) = doc.panel_items().get(id) else { continue };
                let mut after = before.clone();
                if let Some(part) = panel_part_mut(&mut after.kind) {
                    edit.put(part, true)?;
                }
                ops.extend((after != *before).then(|| Op::ModifyPanelItem { id: *id, before: before.clone(), after }));
            }
        }
    }
    let changed = devices.into_iter().filter_map(|(id, after)| {
        let before = keyed.device(id).filter(|d| **d != after)?.clone();
        Some(Op::ModifyDevice { id, before, after })
    });
    ops.splice(0..0, changed);
    ops.extend(set_ops(doc, StripOwner::Project, defaults)?);
    Ok(ops)
}

/// What `bought` records and says.
pub(crate) struct BoughtPlan {
    pub ops: Vec<Op>,
    pub message: String,
}

/// `bought`: how the parts of `rows` are bought, on every line that buys them. A row with a part number is written wherever
/// that part is used, as `partfield` writes; one without, on what it lists.
///
/// # Errors
/// A row of the wires and cables, a unit what it is of does not take, or packs that do not read.
fn plan_bought(keyed: &crate::reports::accessories::Keyed<'_>, rows: &[BomRow], by: BoughtBy, packs: Option<&str>) -> Result<BoughtPlan, CmdError> {
    use crate::reports::Owner;
    let packs = packs.map(str::trim).filter(|p| !p.is_empty());
    match (by, packs) {
        (BoughtBy::Pack, None) => return Err(CmdError::input("Say how many are in a pack, `pack_size`: 10, or 1, 5, 10.")),
        (BoughtBy::Each | BoughtBy::Metres, Some(_)) => return Err(CmdError::input("`pack_size` is for a part bought by the pack.")),
        _ => {}
    }
    let mut names = Vec::new();
    let mut edits: Vec<(Vec<PartPlace<'_>>, Edit<'_>)> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for r in rows {
        if r.section == ecad_model::objects::bom::Section::WiresAndCables {
            return Err(CmdError::refused(format!("{} is bought as its wire type or cable says. Change it there.", r.name())));
        }
        let metres = match by {
            BoughtBy::Each => false,
            BoughtBy::Metres => true,
            BoughtBy::Pack => r.metres || r.stock.is_some(),
        };
        let buying = Buying { from_metres: r.metres || r.stock.is_some(), metres, packs };
        let places = match r.manufacturer_part_no.as_deref() {
            Some(pn) => part_places(keyed, pn, Some(r.manufacturer.as_deref().unwrap_or_default())),
            None => {
                let place = |(o, line): &(Owner, u8)| match o {
                    Owner::Device(d) if *line == 0 => Some(PartPlace::Main(*d)),
                    Owner::Device(d) => Some(PartPlace::Line(*d, *line)),
                    Owner::Loose(i) => Some(PartPlace::Item(*i)),
                    Owner::Enclosure(e) => Some(PartPlace::Enclosure(*e)),
                    Owner::PanelItem(i) => Some(PartPlace::PanelItem(*i)),
                    Owner::Gland(..) | Owner::Ferrules(_) => None,
                };
                r.entries.iter().filter_map(place).collect()
            }
        };
        if places.is_empty() {
            return Err(CmdError::refused(format!("How {} is bought is said where its part is kept, not in this list.", r.name())));
        }
        // Two rows of one part (at two locations) write the same.
        let word = |t: &Option<String>| t.as_deref().unwrap_or_default().trim().to_lowercase();
        if r.manufacturer_part_no.is_none() || seen.insert((word(&r.manufacturer_part_no), word(&r.manufacturer), buying.from_metres)) {
            names.push(r.name());
            edits.push((places, Edit::Bought(buying)));
        }
    }
    let edits: Vec<_> = edits.iter().map(|(places, edit)| (places.as_slice(), *edit)).collect();
    let ops = write_places(keyed, &edits)?;
    let what = match (by, packs) {
        (BoughtBy::Each, _) => "each".to_string(),
        (BoughtBy::Metres, _) => "by the metre".to_string(),
        (BoughtBy::Pack, p) => format!("by the pack of {}", p.unwrap_or_default()),
    };
    let who = if let [one] = names.as_slice() { one.clone() } else { format!("{} parts", names.len()) };
    Ok(BoughtPlan { ops, message: format!("{who}: bought {what}.") })
}

/// The part of what is on a face, when it is bought.
fn panel_part_mut(kind: &mut ecad_model::objects::panel::PanelItemKind) -> Option<&mut ecad_model::objects::parts::PartLine> {
    use ecad_model::objects::panel::PanelItemKind as K;
    match kind {
        K::Rail { part, .. } | K::Trunking { part, .. } | K::FittedPlate { part, .. } => Some(part),
        K::CutOut { .. } | K::Dimension { .. } | K::Busbar { .. } => None,
    }
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// A field as typed: absent (unchanged), null (cleared) or a value.
type FieldValue = Option<Option<TextOrNumber>>;

/// A unit as typed: absent (unchanged), null (cleared: pieces) or a unit.
type UnitValue = Option<Option<Said<ItemUnit>>>;

/// A unit as a call names it: each or m, or their long forms (piece, metres, meter…), in any case.
impl Words for ItemUnit {
    const WORDS: &'static [&'static str] = &["each", "m"];

    fn read(text: &str) -> Option<ItemUnit> {
        parse_unit(text).ok().map(|metres| if metres { ItemUnit::Metres } else { ItemUnit::Each })
    }
}

/// Where the BOM lists a part, as given: absent (unchanged), null (cleared: what the thing is says it), or where.
type OnBomValue = Option<Option<ecad_model::objects::parts::OnBom>>;

/// `on` as the field's text (`None`: cleared).
fn on_bom_text(on: OnBomValue) -> FieldValue {
    on.map(|t| t.map(|t| TextOrNumber::Text(ecad_model::Word::word(t).to_string())))
}

/// `unit` as the field's text (`None`: cleared).
fn unit_text(unit: UnitValue) -> FieldValue {
    unit.map(|u| u.map(|u| TextOrNumber::Text(ecad_model::Word::word(u.0).to_string())))
}

/// The fields given, each with its value as text (`None`: cleared).
fn given<K>(fields: impl IntoIterator<Item = (K, FieldValue)>) -> Vec<(K, Option<String>)> {
    fields.into_iter().filter_map(|(k, v)| v.map(|v| (k, v.map(|t| t.text())))).collect()
}

/// An answer echoing its `message`.
fn echoed<R: 'static>(out: Outcome<R>) -> Outcome<R> {
    out.echo_message()
}

/// The words of a part line's `type`, as its schema lists them; it also takes a name of the person's own.
struct PartTypeWords;

impl JsonSchema for PartTypeWords {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PartTypeWords".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "examples": ecad_model::objects::parts::PartType::BUILT_IN.map(|(_, word, _)| word)})
    }
}

/// The fields of one part line (null clears a field).
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct LineParams {
    /// The part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: FieldValue,
    /// The manufacturer.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer: FieldValue,
    /// What the part is.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: FieldValue,
    /// What the accessory is: one of these words, the name of a saved type, or `custom:` and a name of your own
    /// (`custom:Brake`). Null: an accessory, nothing more said. It changes no quantity and no BOM tick.
    #[serde(default, rename = "type", deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<PartTypeWords>")]
    pub part_type: FieldValue,
    /// Who it is ordered from.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier: FieldValue,
    /// The web address of the manufacturer's page or document about it (http:// or https://).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub datasheet: FieldValue,
    /// The web address of the company's own place for it (http:// or https://).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub link: FieldValue,
    /// The sizes it is sold in, `10` or `1, 5, 10`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack_size: FieldValue,
    /// The supplier part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: FieldValue,
    /// How many (pieces, or metres with unit m).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub qty: FieldValue,
    /// Pieces or metres.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub unit: UnitValue,
    /// Where the BOM lists it: `listed` (null), `consumables` or `left_out`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: OnBomValue,
    /// The length one piece is sold in, in metres: the BOM then buys whole pieces (unit m only).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub stock_length: FieldValue,
    /// With `set` only: the kit the line belongs to (an add names it with the call's `kit`).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub kit: FieldValue,
    /// The sub-items the line is for ("1,2,4").
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub r#for: FieldValue,
    /// The contacts one of it has, as `setprop contacts` takes them (`1NO+1NC`, `53/54 NO`): the device's, while no list is typed
    /// on the device itself. Qty counts them; a spare adds none.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub contacts: FieldValue,
    /// The sizes of wire its own terminals take, `0.14-4`, `26-12 AWG` or both with a comma between.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub wire_sizes: FieldValue,
    /// On a connector: the half the line belongs to (s or p).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub half: FieldValue,
}

/// Several lines to add, or one. (A list is tried first: a struct also reads from a list.)
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum AddParam {
    /// Several lines (at most 20).
    Many(Vec<LineParams>),
    /// One line.
    One(Box<LineParams>),
}

/// Adds part lines to each device (`{component | devices, add, kit?}`, at most 20 lines), sets a line's fields
/// (`{component, line, set}`), removes a line (`{component, line, remove: true}`), makes a line the main part and the main
/// part that line (`{component, line, main: true}`), or makes the lines that repeat one part one line (`{component, line,
/// repeats}`). One transaction. With the devices alone it answers their lines and
/// the type of each, changing nothing.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PartlineParams {
    /// The device or strip. A line added to a connector's half (-X10.P) is that half's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceOrHalf>,
    /// Several devices or strips.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devices: Option<Bounded<DeviceOrHalf, 0, MAX_COMPONENTS>>,
    /// The line to add, or a list of lines (at most 20).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add: Option<AddParam>,
    /// With `add`: the kit the lines belong to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<String>,
    /// With `set`, `remove`, `main` or `repeats`: the line's number (1 to 99; with `repeats`, 0 is the main part).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// The line's fields to set (null clears a field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<LineParams>,
    /// True removes the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<bool>,
    /// True makes the line the device's main part, and its main part that line. Given again, it puts them back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<bool>,
    /// With `line` (0: the main part): the lines that give the same part to the same place become one, the main part
    /// when it is one of them, else the first. `merge` adds their quantities up, `remove` keeps that line's own.
    /// Blanks are filled from the others; refused while the lines disagree on a field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats: Option<Repeats>,
}

/// The fields of an item (null clears a field).
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ItemParams {
    /// Its user fields.
    #[schemars(description = crate::user_fields::given_help("Its user fields"))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<crate::user_fields::Given>,
    /// Its tag, such as -WD1 (optional).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub tag: FieldValue,
    /// What the item is.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: FieldValue,
    /// Pieces or metres.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub unit: UnitValue,
    /// How many (pieces, or metres with unit m).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub qty: FieldValue,
    /// Where it goes: a location tag such as +CP1.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub location: FieldValue,
    /// What it is for: a function tag such as =PUMP.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub function: FieldValue,
    /// The part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: FieldValue,
    /// The manufacturer.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer: FieldValue,
    /// Who it is ordered from.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier: FieldValue,
    /// The web address of the manufacturer's page or document about it (http:// or https://).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub datasheet: FieldValue,
    /// The web address of the company's own place for it (http:// or https://).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub link: FieldValue,
    /// The sizes it is sold in, `10` or `1, 5, 10`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack_size: FieldValue,
    /// The supplier part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: FieldValue,
    /// Where the BOM lists it: `listed` (null), `consumables` or `left_out`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: OnBomValue,
    /// The length one piece is sold in, in metres: the BOM then buys whole pieces (unit m only).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub stock_length: FieldValue,
}

/// Adds a loose bill-of-materials item (`{description, qty?, unit?, location?, function?, manufacturer_part_no?, manufacturer?,
/// supplier_part_no?}`), edits one (`{item, set}`), or deletes one (`{item, delete: true}`). One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct BomitemParams {
    /// The item (a loose part's id) to edit or delete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<LoosePartId>,
    /// With `item`: the fields to set (null clears a field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<ItemParams>,
    /// With `item`: true deletes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete: Option<bool>,
    /// A new item: its user fields.
    #[schemars(description = crate::user_fields::given_help("A new item: its user fields"))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<crate::user_fields::Given>,
    /// A new item: its tag, such as -WD1 (optional).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub tag: FieldValue,
    /// A new item: what it is.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: FieldValue,
    /// A new item: pieces or metres.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub unit: UnitValue,
    /// A new item: how many (pieces, or metres with unit m).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub qty: FieldValue,
    /// A new item: where it goes, a location tag such as +CP1.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub location: FieldValue,
    /// A new item: what it is for: a function tag such as =PUMP.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub function: FieldValue,
    /// A new item: the part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: FieldValue,
    /// A new item: the manufacturer.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer: FieldValue,
    /// A new item: who it is ordered from.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier: FieldValue,
    /// A new item: the web address of the manufacturer's page or document about it (http:// or https://).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub datasheet: FieldValue,
    /// A new item: the web address of the company's own place for it (http:// or https://).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub link: FieldValue,
    /// A new item: the sizes it is sold in, `10` or `1, 5, 10`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack_size: FieldValue,
    /// A new item: the supplier part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: FieldValue,
    /// A new item: where the BOM lists it, `listed`, `consumables` or `left_out`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: OnBomValue,
    /// A new item: the length one piece is sold in, in metres (unit m only).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub stock_length: FieldValue,
}

/// Sets one field of a part wherever the part is used: on each device, part line, terminal strip, connector half, item,
/// enclosure and rail with this part number. One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartfieldParams {
    /// The part number.
    pub manufacturer_part_no: String,
    /// Only parts of this manufacturer; `""` for only those with none typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// The field.
    pub field: Said<PartField>,
    /// Its value, or null to clear it.
    #[serde(deserialize_with = "nullable")]
    #[schemars(required, with = "OrNull<TextOrNumber>")]
    pub value: FieldValue,
}

impl LineParams {
    fn fields(self) -> LineFields {
        given([
            (Field::ManufacturerPartNo, self.manufacturer_part_no),
            (Field::Manufacturer, self.manufacturer),
            (Field::Description, self.description),
            (Field::Type, self.part_type),
            (Field::SupplierPartNo, self.supplier_part_no),
            (Field::Supplier, self.supplier),
            (Field::Datasheet, self.datasheet),
            (Field::Link, self.link),
            (Field::PackSize, self.pack_size),
            (Field::Qty, self.qty),
            (Field::Unit, unit_text(self.unit)),
            (Field::OnBom, on_bom_text(self.on_bom)),
            (Field::StockLength, self.stock_length),
            (Field::Kit, self.kit),
            (Field::For, self.r#for),
            (Field::Half, self.half),
            (Field::Contacts, self.contacts),
            (Field::WireSizes, self.wire_sizes),
        ])
    }
}

impl ItemParams {
    fn fields(self) -> ItemFields {
        given([
            ("tag", self.tag),
            ("description", self.description),
            ("unit", unit_text(self.unit)),
            ("qty", self.qty),
            ("location", self.location),
            ("function", self.function),
            ("manufacturer_part_no", self.manufacturer_part_no),
            ("manufacturer", self.manufacturer),
            ("supplier_part_no", self.supplier_part_no),
            ("supplier", self.supplier),
            ("datasheet", self.datasheet),
            ("link", self.link),
            ("pack_size", self.pack_size),
            ("on_bom", on_bom_text(self.on_bom)),
            ("stock_length", self.stock_length),
        ])
        .into_iter()
        .collect()
    }
}

/// `partline {line, repeats}`: the lines of each device that repeat its line `line` made one.
fn one_line(doc: &Document, cs: &[DeviceId], line: Option<u64>, what: Repeats) -> Result<Outcome<PartlineReply>, CmdError> {
    let line = line.and_then(|n| u8::try_from(n).ok()).ok_or_else(|| CmdError::input("`line` (0: the main part) is required with `repeats`."))?;
    let (mut ops, mut rows, mut said) = (Vec::new(), Vec::new(), Vec::new());
    for c in cs {
        let before = doc.devices().get(c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
        let (after, n, kept) = crate::reports::repeats::planned(doc, *c, line, what)?;
        let tag = crate::devices::tags::tag_words(doc, *c);
        said.push(format!("{tag} has one line of {}, quantity {}.", kept.manufacturer_part_no().unwrap_or_default(), kept.count()));
        ops.push(Op::ModifyDevice { id: *c, before: before.clone(), after });
        rows.push((*c, vec![n]));
    }
    let label = match what {
        Repeats::Merge => "Merge part lines",
        Repeats::Remove => "Remove repeated part line",
    };
    let said = said.join(" ");
    Ok(echoed(Outcome::edit_then(label, ops, move |doc: &Document| partline_reply(doc, &rows, Some(&said)))))
}

/// `partline {line, main}`: that line of each device its main part, and its main part that line.
fn main_part(doc: &Document, cs: &[DeviceId], line: Option<u64>) -> Result<Outcome<PartlineReply>, CmdError> {
    let line = line.and_then(|n| u8::try_from(n).ok()).ok_or_else(|| CmdError::input("`line` (1 for the first) is required with `main`."))?;
    let (mut ops, mut rows, mut said) = (Vec::new(), Vec::new(), Vec::new());
    for c in cs {
        let before = doc.devices().get(c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
        let swapped = crate::reports::main_part::planned(doc, *c, line)?;
        let tag = crate::devices::tags::tag_words(doc, *c);
        let old = if swapped.kept { format!("; the part it was is part line {line}") } else { String::new() };
        let lost = if swapped.lost.is_empty() { String::new() } else { format!(" A main part has no {}.", swapped.lost.join(", ")) };
        said.push(format!("Part line {line} of {tag} is its main part{old}.{lost}"));
        ops.push(Op::ModifyDevice { id: *c, before: before.clone(), after: swapped.after });
        rows.push((*c, if swapped.kept { vec![0, line] } else { vec![0] }));
    }
    let said = said.join(" ");
    Ok(echoed(Outcome::edit_then("Make main part", ops, move |doc: &Document| partline_reply(doc, &rows, Some(&said)))))
}

/// `partline`: a device's part lines.
pub enum Partline {}
impl Request for Partline {
    const ID: &'static str = "partline";
    type Params = PartlineParams;
    type Reply = PartlineReply;
}

impl Generic for Partline {
    const TITLE: &'static str = "Part Line";

    fn run(p: PartlineParams, cx: &mut Cx<'_>) -> Result<Outcome<PartlineReply>, CmdError> {
        if let Some(what) = p.repeats {
            if p.add.is_some() || p.set.is_some() || p.remove.is_some() || p.kit.is_some() || p.main.is_some() {
                return Err(CmdError::input("Give `repeats` with `device` and `line` alone."));
            }
            let cs = partline_targets(cx.doc, p.device, p.devices.map(|c| c.0))?;
            return one_line(cx.doc, &whole(&cs), p.line, what);
        }
        if p.main == Some(true) {
            if p.add.is_some() || p.set.is_some() || p.remove.is_some() || p.kit.is_some() {
                return Err(CmdError::input("Give `main` with `device` and `line` alone."));
            }
            let cs = partline_targets(cx.doc, p.device, p.devices.map(|c| c.0))?;
            return main_part(cx.doc, &whole(&cs), p.line);
        }
        let change = match p.add {
            Some(add) => {
                let lines = match add {
                    AddParam::One(l) => vec![l.fields()],
                    AddParam::Many(ls) => ls.into_iter().map(LineParams::fields).collect(),
                };
                PartlineChange::Add { lines, kit: p.kit }
            }
            // The devices alone: what they have, changing nothing.
            None if p.line.is_none() && p.set.is_none() && p.remove.is_none() && p.kit.is_none() => {
                let cs = whole(&partline_targets(cx.doc, p.device, p.devices.map(|c| c.0))?);
                let lines = |c: &DeviceId| {
                    let props = crate::reports::accessories::line_props(cx.doc, *c);
                    (*c, used_lines(&props).into_iter().collect::<Vec<u8>>())
                };
                return Ok(echoed(Outcome::answer(partline_reply(cx.doc, &cs.iter().map(lines).collect::<Vec<_>>(), None))));
            }
            None => PartlineChange::Edit { line: p.line, remove: p.remove == Some(true), set: p.set.map(LineParams::fields) },
        };
        let doc = cx.doc;
        let cs = partline_targets(doc, p.device, p.devices.map(|c| c.0))?;
        // The part-line rules read numbered keys: planned on the devices written out so, read back into accessories.
        let keyed = crate::reports::accessories::keyed(doc, Some(&whole(&cs)));
        let mut plan = plan_partline(&keyed, &cs, change)?;
        plan.ops = crate::reports::accessories::fold(&keyed, plan.ops)?;
        if plan.ops.is_empty() {
            return Ok(echoed(Outcome::answer(partline_reply(doc, &plan.rows, None))));
        }
        let (rows, message) = (plan.rows, plan.message);
        Ok(echoed(Outcome::edit_then(plan.label, plan.ops, move |doc: &Document| partline_reply(doc, &rows, Some(&message)))))
    }
}

/// What `bomitem` answers: the item, whether it changed, and what was done.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct BomitemReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The item.
    pub item: LoosePartId,
    /// Its user fields that have a name or a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_fields: Vec<crate::user_fields::UserField>,
    /// What was done, in words (absent when nothing changed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl Reply for BomitemReply {}

/// `bomitem`: a loose bill-of-materials item.
pub enum Bomitem {}
impl Request for Bomitem {
    const ID: &'static str = "bomitem";
    type Params = BomitemParams;
    type Reply = BomitemReply;
}

impl Generic for Bomitem {
    const TITLE: &'static str = "BOM Item";

    fn check(p: &BomitemParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        // An add takes item fields only.
        match p.item {
            Some(_) => Ok(()),
            None => match [("delete", p.delete.is_some()), ("set", p.set.is_some())].into_iter().find(|k| k.1) {
                Some(k) => Err(not_an_item_field(k.0)),
                None => Ok(()),
            },
        }
    }

    fn run(p: BomitemParams, cx: &mut Cx<'_>) -> Result<Outcome<BomitemReply>, CmdError> {
        Self::check(&p, cx.registry)?;
        let change = match p.item {
            Some(item) => ItemChange::Edit {
                item,
                delete: p.delete == Some(true),
                user: p.set.as_ref().and_then(|s| s.user.clone()).unwrap_or_default(),
                set: p.set.map(ItemParams::fields),
            },
            None => {
                let fields = ItemParams {
                    tag: p.tag,
                    description: p.description,
                    unit: p.unit,
                    qty: p.qty,
                    location: p.location,
                    function: p.function,
                    manufacturer_part_no: p.manufacturer_part_no,
                    manufacturer: p.manufacturer,
                    supplier_part_no: p.supplier_part_no,
                    supplier: p.supplier,
                    datasheet: p.datasheet,
                    link: p.link,
                    pack_size: p.pack_size,
                    on_bom: p.on_bom,
                    stock_length: p.stock_length,
                    user: None,
                };
                ItemChange::Add { fields: fields.fields(), user: p.user.unwrap_or_default() }
            }
        };
        let mut plan = plan_bomitem(cx.doc, cx.ids, change)?;
        let edited = plan.ops.iter().find_map(|op| if let Op::ModifyLoosePart { after, .. } = op { Some(after.clone()) } else { None });
        if let Some(after) = edited {
            // An item bought on a row of its own is the same row under its new words.
            let own = [(crate::reports::Owner::Loose(plan.item), 0)];
            plan.ops.extend(follow(
                cx,
                |r| r.entries == own && r.devices.is_empty(),
                |r| {
                    r.manufacturer = after.part.manufacturer().map(str::to_string);
                    r.manufacturer_part_no = after.part.manufacturer_part_no().map(str::to_string);
                    r.description = after.part.description.as_ref().map(ToString::to_string);
                    r.metres = after.part.counted_in() == ItemUnit::Metres && r.stock.is_none();
                },
            ));
        }
        let item = plan.item;
        let user_fields = move |doc: &Document| {
            let values = doc.loose_parts().get(&item).map(|p| &p.user);
            values.map(|v| crate::user_fields::rows(doc, ecad_model::objects::fields::Object::Item, v)).unwrap_or_default()
        };
        let Some(message) = plan.message else {
            return Ok(Outcome::answer(BomitemReply { changed: false, item, user_fields: user_fields(cx.doc), message: None }));
        };
        let answer = move |doc: &Document| BomitemReply { changed: true, item, user_fields: user_fields(doc), message: Some(message) };
        Ok(echoed(Outcome::edit_then(plan.label, plan.ops, answer)))
    }
}

/// What `partfield` answers: how many parts it set, and what was done.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PartfieldReply {
    /// Whether anything changed.
    pub changed: bool,
    /// How many places the part is used in.
    pub parts: usize,
    /// What was done, in words.
    pub message: String,
}

impl Reply for PartfieldReply {}

/// `partfield`: one field of a part, wherever the part is used.
pub enum Partfield {}
impl Request for Partfield {
    const ID: &'static str = "partfield";
    type Params = PartfieldParams;
    type Reply = PartfieldReply;
}

impl Generic for Partfield {
    const TITLE: &'static str = "Set part field";

    fn run(p: PartfieldParams, cx: &mut Cx<'_>) -> Result<Outcome<PartfieldReply>, CmdError> {
        let value = p.value.flatten().map(|t| t.text());
        // The part-line rules read numbered keys: planned on the devices written out so, read back into accessories.
        let keyed = crate::reports::accessories::keyed(cx.doc, None);
        let mut plan = plan_partfield(&keyed, &p.manufacturer_part_no, p.manufacturer.as_deref(), p.field.0, value.as_deref())?;
        plan.ops = crate::reports::accessories::fold(&keyed, plan.ops)?;
        let changed = !plan.ops.is_empty();
        if changed && matches!(p.field.0, PartField::ManufacturerPartNo | PartField::Manufacturer | PartField::Description) {
            let same = |a: Option<&str>, b: &str| same_text(a) == same_text(Some(b));
            let of = |r: &BomRow| {
                same(r.manufacturer_part_no.as_deref(), &p.manufacturer_part_no)
                    && p.manufacturer.as_ref().is_none_or(|m| same(r.manufacturer.as_deref(), m))
            };
            let value = value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
            plan.ops.extend(follow(cx, of, |r| match p.field.0 {
                PartField::ManufacturerPartNo => r.manufacturer_part_no.clone_from(&value),
                PartField::Manufacturer => r.manufacturer.clone_from(&value),
                _ => r.description.clone_from(&value),
            }));
        }
        let answer = PartfieldReply { changed, parts: plan.parts, message: plan.message };
        Ok(echoed(Outcome::edit_if_any(Self::TITLE, plan.ops, answer)))
    }
}

/// One row of the BOM, or several.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Rows {
    /// Several.
    Many(Vec<BomRowId>),
    /// One.
    One(BomRowId),
}

impl Rows {
    /// Each of them once.
    pub(crate) fn each(self) -> std::collections::BTreeSet<BomRowId> {
        match self {
            Rows::Many(v) => v.into_iter().collect(),
            Rows::One(r) => [r].into(),
        }
    }
}

ecad_model::word_enum! {
    /// How a part is bought.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BoughtBy {
        /// One by one: its Qty counts pieces.
        Each,
        /// By the metre: its Qty is a length.
        #[strum(serialize = "m")]
        Metres,
        /// By the pack: its Qty counts what it did, and what is ordered is the whole packs that cover it.
        Pack,
    }
}

/// Sets how the parts of BOM rows are bought: each, by the metre, or by the pack, which alone has a pack size. It is written
/// wherever the part is used. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoughtParams {
    /// The row, as `bom` gives it in `row`, or a list of them.
    pub row: Rows,
    /// `each`, `m` or `pack`.
    pub by: BoughtBy,
    /// By the pack: the sizes it is sold in, `10` or `1, 5, 10`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack_size: Option<TextOrNumber>,
}

/// What `bought` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BoughtReply {
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
}

impl Reply for BoughtReply {}

/// `bought`: how parts of the BOM are bought.
pub enum Bought {}
impl Request for Bought {
    const ID: &'static str = "bought";
    type Params = BoughtParams;
    type Reply = BoughtReply;
}

/// The refusal when the BOM has no row a call names.
fn no_row() -> CmdError {
    CmdError::not_found("BOM row", "The BOM has no such row now. Take `row` from the row as `bom` gives it.")
}

impl Generic for Bought {
    const TITLE: &'static str = "How It Is Bought";

    fn run(p: BoughtParams, cx: &mut Cx<'_>) -> Result<Outcome<BoughtReply>, CmdError> {
        let models = cx.derived.reports(cx.doc);
        let rows = models.bom_rows_named(cx.doc, &p.row.each()).ok_or_else(no_row)?;
        // The part-line rules read numbered keys: planned on the devices written out so, read back into accessories.
        let keyed = crate::reports::accessories::keyed(cx.doc, None);
        let mut plan = plan_bought(&keyed, &rows, p.by, p.pack_size.map(|t| t.text()).as_deref())?;
        plan.ops = crate::reports::accessories::fold(&keyed, plan.ops)?;
        if !plan.ops.is_empty() && p.by != BoughtBy::Pack {
            let of = |r: &BomRow| rows.iter().any(|x| x.id.as_ref().map(|id| &id.part) == r.id.as_ref().map(|id| &id.part));
            plan.ops.extend(follow(cx, of, |r| {
                r.metres = p.by == BoughtBy::Metres;
                r.stock = None;
            }));
        }
        let reply = BoughtReply { changed: !plan.ops.is_empty(), message: plan.message };
        Ok(echoed(Outcome::edit_if_any("How it is bought", plan.ops, reply)))
    }
}

/// Sets the Order qty of BOM rows: a pack size the part comes in, whose packs are counted again when the row's Qty
/// changes, or an order of your own, which stays (when the Qty is another one, the BOM and Checks say so). Null: the
/// smallest pack the part comes in again. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BomorderParams {
    /// The row, as `bom` gives it in `row`, or a list of them: each gets the order.
    pub row: Rows,
    /// A pack size of the row (`packs of 5`; `packs of 1`: singly), or your own: a quantity (`12`, `30 m`) or words (`1 x 25 m
    /// reel`). Null clears it.
    #[serde(deserialize_with = "nullable")]
    #[schemars(required, with = "OrNull<TextOrNumber>")]
    pub order: FieldValue,
}

/// What `bomorder` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BomorderReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The Order qty as the row, or the first of several, shows it now; absent when the row is not on the BOM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    /// What was done, in words.
    pub message: String,
}

impl Reply for BomorderReply {}

/// `bomorder`: the Order qty of a BOM row.
pub enum Bomorder {}
impl Request for Bomorder {
    const ID: &'static str = "bomorder";
    type Params = BomorderParams;
    type Reply = BomorderReply;
}

impl Generic for Bomorder {
    const TITLE: &'static str = "Order Qty";
    const PAGES: Pages = Pages::Any;

    fn run(p: BomorderParams, cx: &mut Cx<'_>) -> Result<Outcome<BomorderReply>, CmdError> {
        let models = cx.derived.reports(cx.doc);
        let rows = p.row.each();
        let text = p.order.flatten().map(|t| t.text()).filter(|t| !t.trim().is_empty());
        let clearing = text.is_none();
        let (mut ops, mut said, mut shown) = (Vec::new(), Vec::new(), None);
        for id in rows {
            let found = models.bom_row(cx.doc, &id);
            let before = cx.doc.bom_orders().get(&id).cloned();
            let name = found.as_ref().map_or_else(|| id.part.words(), BomRow::name);
            let Some(text) = &text else {
                said.push(if before.is_some() {
                    format!("{name}: Order qty cleared.")
                } else {
                    format!("{name}: nothing is kept for its Order qty.")
                });
                shown = shown.or(found.map(|r| BomRow { order: None, ..r }.order_text()));
                ops.extend(before.map(|b| Op::SetBomOrder { row: Box::new(id), before: Some(b), after: None }));
                continue;
            };
            let mut row = found.ok_or_else(no_row)?;
            let order = row
                .order_said(text)
                .ok_or_else(|| CmdError::refused(format!("The Order qty is more than 0, or one line of at most {MAX_ORDER} characters.")))?;
            let changed = before.as_ref() != Some(&order);
            row.order = Some(order.clone());
            let now = row.order_text();
            said.push(if changed { format!("{name}: Order qty {now}.") } else { format!("{name}: the Order qty is already {now}.") });
            shown = shown.or(Some(now));
            if changed {
                ops.push(Op::SetBomOrder { row: Box::new(id), before, after: Some(order) });
            }
        }
        let reply = BomorderReply { changed: !ops.is_empty(), order: shown, message: said.join(" ") };
        Ok(echoed(Outcome::edit_if_any(if clearing { "Clear order quantity" } else { "Order quantity" }, ops, reply)))
    }
}

/// How the BOM is made: which cables and wires it lists. Only what is given changes; null
/// takes the company standard's again. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BomsetupParams {
    /// The cables listed when neither the cable nor its type says: `premade`, `all` or `none`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub cables: Option<Option<CablesOnBom>>,
    /// Whether wire is listed when its type does not say: `out` or `in`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub wires: Option<Option<WiresOnBom>>,
    /// project (default), or standard: the company's defaults, which the project then follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Said<Level>>,
}

/// What `bomsetup` answers: the setup the BOM is made by now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BomsetupReply {
    /// Whether anything changed.
    pub changed: bool,
    pub cables: CablesOnBom,
    pub wires: WiresOnBom,
}

impl Reply for BomsetupReply {}

/// `bomsetup`: how the BOM is made.
pub enum Bomsetup {}
impl Request for Bomsetup {
    const ID: &'static str = "bomsetup";
    type Params = BomsetupParams;
    type Reply = BomsetupReply;
}

impl Generic for Bomsetup {
    const TITLE: &'static str = "BOM Setup";
    const PAGES: Pages = Pages::Any;

    fn run(p: BomsetupParams, cx: &mut Cx<'_>) -> Result<Outcome<BomsetupReply>, CmdError> {
        use crate::styles::commands::defaults::{Target, ops};
        let level = p.level.map_or(Level::Project, |l| l.0);
        let word = |w: &str| w.to_string();
        let given = [
            (&crate::defaults::bom::CABLES, p.cables.map(|v| v.map(|v| word(v.word())))),
            (&crate::defaults::bom::WIRES, p.wires.map(|v| v.map(|v| word(v.word())))),
        ];
        let mut out = Vec::new();
        for (entry, value) in given {
            let Some(value) = value else { continue };
            out.extend(ops(cx.doc, entry, level, Target::Project, value)?);
            // The project's own value would hide the company's.
            if level == Level::Standard {
                out.extend(ops(cx.doc, entry, Level::Project, Target::Project, None)?);
            }
        }
        let changed = !out.is_empty();
        Ok(Outcome::edit_then("BOM setup", out, move |doc| {
            let s = Setup::of(doc);
            BomsetupReply { changed, cables: s.cables, wires: s.wires }
        }))
    }
}
