//! `customtype`: the values typed for one cable, wire or gland (**Custom**), and **Save as type**, for them and for the
//! part type of an accessory.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_model::objects::parts::PartType;
use ecad_model::objects::styles::{RecordKind, StyleBody, StyleRecord, is_name};
use ecad_model::{DeviceId, Document, Op, StyleLayer, StyleRef, WireId};

use crate::cables::commands::cables::{CableInput, cable_named, edit_ops};
use crate::cables::{CableField, Side};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::styles::commands::styles::{FieldParam, StyleRow, field_inputs, fields, style_row};
use crate::styles::custom::{self, On};
use crate::styles::{self, cable};

/// The refusal of a type named by the word that picks **Custom**.
pub(crate) const RESERVED: &str = "Custom is the choice for values typed on one cable, wire, gland or accessory; choose another name.";

/// The own values of one cable, one wire, or the gland at one end of a cable (**Custom** on their lists), instead of a
/// type from the list. Name one of `wire`, `cable`, or `cable` with `end`. It becomes Custom when it is not yet, with
/// nothing filled in. What is blank gives no result where it would be used; no check asks for it. `save_as` keeps the
/// values as a named type on the list, which it then uses. With `device` and `line`, `save_as` keeps the part type of that
/// accessory instead: a type is its name alone.
#[derive(Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CustomtypeParams {
    /// The cable: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// With `cable`: the gland at this end, not the cable's own type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<EndWord>,
    /// The wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// With `line` and `save_as`: the device whose accessory it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// With `device`: the accessory's line number (from 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u8>,
    /// The values to set, by the keys `styles` lists for a cable type, wire type or gland type; null clears one. For a wire also
    /// `size` and `colours` (on the wire itself), and `amps`, `resistance` (Ω/km) and `manufacturer_part_no` of that size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, Option<FieldParam>>>,
    /// **Save as type**: the name the values are kept under on the list. A core count, shield or part
    /// typed on the cable itself goes with them; a wire keeps its size and colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_as: Option<String>,
}

ecad_model::word_enum! {
    /// An end of a cable.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum EndWord {
        /// The end it runs from.
        From,
        /// The end it runs to.
        To,
    }
}

impl From<Side> for EndWord {
    fn from(s: Side) -> EndWord {
        match s {
            Side::From => EndWord::From,
            Side::To => EndWord::To,
        }
    }
}

impl From<EndWord> for Side {
    fn from(e: EndWord) -> Side {
        match e {
            EndWord::From => Side::From,
            EndWord::To => Side::To,
        }
    }
}

impl CustomtypeParams {
    /// The call acting on `on`.
    pub fn on(on: On) -> CustomtypeParams {
        match on {
            On::Cable(k) => CustomtypeParams { cable: Some(k.hex()), ..Default::default() },
            On::Gland(k, side) => CustomtypeParams { cable: Some(k.hex()), end: Some(side.into()), ..Default::default() },
            On::Wire(w) => CustomtypeParams { wire: Some(w), ..Default::default() },
        }
    }
}

/// `customtype`: one object's own values.
pub enum Customtype {}
impl Request for Customtype {
    const ID: &'static str = "customtype";
    type Params = CustomtypeParams;
    type Reply = CustomtypeReply;
}

/// `customtype`'s answer: the values as they are after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CustomtypeReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The type it uses now: its own values, or the named type they were saved as.
    #[serde(rename = "type")]
    pub values: StyleRow,
}
impl Reply for CustomtypeReply {}

/// An edit being built: its ops, and the document as they leave it.
struct Steps {
    doc: Document,
    ops: Vec<Op>,
}

impl Steps {
    fn add(&mut self, ops: Vec<Op>) -> Result<(), CmdError> {
        for op in ops {
            op.apply(&mut self.doc)?;
            self.ops.push(op);
        }
        Ok(())
    }

    /// Write `after` as the record of `id`.
    fn write(&mut self, on: On, id: &StyleRef, after: StyleRecord) -> Result<(), CmdError> {
        let cat = on.catalogue();
        styles::check_record(&self.doc, cat, id, StyleLayer::Project, &after)?;
        let before = ecad_model::objects::styles::record(&self.doc, StyleLayer::Project, cat.catalogue, id).cloned();
        if before.as_ref() == Some(&after) {
            return Ok(());
        }
        self.add(vec![Op::SetStyle { layer: StyleLayer::Project, catalogue: cat.catalogue, id: id.clone(), before, after: Some(after) }])
    }

    /// Change the cable or wire `on` is, or is of: `cable` for a cable, `wire` for a wire.
    fn edit(&mut self, cx: &mut Cx<'_>, on: On, cable: &CableInput, wire: impl Fn(&mut ecad_model::Wire)) -> Result<(), CmdError> {
        let ops = match on {
            On::Cable(k) | On::Gland(k, _) => edit_ops(&self.doc, cx.ids, cx.tag_high, k, cable, false)?.0,
            On::Wire(w) => {
                let before = self.doc.wires().get(&w).ok_or(CmdError::NotFound(ecad_model::Noun::Wire))?.clone();
                let mut after = before.clone();
                wire(&mut after);
                if after == before { Vec::new() } else { vec![Op::ModifyWire { id: w, before, after }] }
            }
        };
        self.add(ops)
    }

    /// Give `on` the type `id`.
    fn give(&mut self, cx: &mut Cx<'_>, on: On, id: &StyleRef) -> Result<(), CmdError> {
        self.edit(cx, on, &naming(on, id), |w| w.wire_type = Some(id.clone()))
    }
}

/// The cable fields that name `id` as `on`'s type.
fn naming(on: On, id: &StyleRef) -> CableInput {
    let mut c = CableInput::default();
    match on {
        On::Cable(_) => c.cable_type = Some(Some(id.text())),
        On::Gland(_, side) => c.end_mut(side).gland = Some(Some(id.text())),
        On::Wire(_) => {}
    }
    c
}

/// The fields a cable may say itself that its type says too, with the type's key.
const CABLE_OWN: [(CableField, &str); 11] = [
    (CableField::Cores, cable::TYPE_CORES),
    (CableField::Shield, cable::TYPE_SHIELD),
    (CableField::Supplied, cable::TYPE_SUPPLIED),
    (CableField::Manufacturer, "manufacturer"),
    (CableField::ManufacturerPartNo, "manufacturer_part_no"),
    (CableField::Supplier, "supplier"),
    (CableField::SupplierPartNo, "supplier_part_no"),
    (CableField::Datasheet, "datasheet"),
    (CableField::Link, "link"),
    (CableField::PackSize, "pack_size"),
    (CableField::OnBom, "on_bom"),
];

/// What `on` says itself of what its type says too, by the type's keys.
fn own_values(doc: &Document, on: On) -> Vec<(String, Option<String>)> {
    let own: Vec<(&str, Option<String>)> = match on {
        On::Cable(k) => CABLE_OWN.into_iter().map(|(f, key)| (key, crate::cables::read(doc, k, f))).collect(),
        On::Gland(..) => Vec::new(),
        // A wire's size and colours are its own; its type has a line for each size.
        On::Wire(_) => Vec::new(),
    };
    own.into_iter().filter(|(_, v)| v.is_some()).map(|(k, v)| (k.to_string(), v)).collect()
}

/// The object `p` names.
fn named(doc: &Document, p: &CustomtypeParams) -> Result<On, CmdError> {
    match (&p.cable, p.end, p.wire) {
        (Some(c), None, None) => Ok(On::Cable(cable_named(doc, c)?)),
        (Some(c), Some(end), None) => Ok(On::Gland(cable_named(doc, c)?, end.into())),
        (None, None, Some(w)) if doc.wires().contains_key(&w) => Ok(On::Wire(w)),
        (None, None, Some(_)) => Err(CmdError::NotFound(ecad_model::Noun::Wire)),
        _ => Err(CmdError::input("Give one of `wire`, `cable`, `cable` with `end`, or `device` with `line`.")),
    }
}

/// Refuses `name` for a new type of `cat`: not a name, the word for Custom, or one already on the list.
fn free_name(doc: &Document, cat: &ecad_model::registry::styles::Catalogue, name: &str) -> Result<(), CmdError> {
    if !is_name(name) {
        return Err(CmdError::refused(super::styles::STYLE_NEEDS_NAME));
    }
    if custom::is_word(name) {
        return Err(CmdError::refused(RESERVED));
    }
    if !ecad_model::registry::styles::called(doc, cat, name).is_empty() {
        return Err(CmdError::in_use(name.to_string(), format!("A {} is already called {name:?}; choose another name.", cat.one.to_lowercase())));
    }
    Ok(())
}

/// **Save as type** on accessory `line` of device `c`: `name` goes on the list of part types, and is that line's.
fn save_part_type(cx: &mut Cx<'_>, c: DeviceId, line: Option<u8>, name: Option<&str>) -> Result<Outcome<CustomtypeReply>, CmdError> {
    let cat = &styles::parttype::CATALOGUE;
    let name = name.map(str::trim).ok_or_else(|| CmdError::input("Give `save_as`: the name of the part type."))?;
    let before = cx.doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?.clone();
    let mut after = before.clone();
    let accessory = line.and_then(|n| usize::from(n).checked_sub(1)).and_then(|i| after.accessories.get_mut(i));
    let accessory = accessory.ok_or_else(|| CmdError::input("Give `line`: the number of one of the device's accessories, from 1."))?;
    free_name(cx.doc, cat, name)?;
    let PartType::Custom(own) = PartType::named(name).map_err(|e| CmdError::refused(format!("The name: {e}.")))? else {
        return Err(CmdError::refused(format!("{name} is a part type already; pick it from the list.")));
    };
    let id = StyleRef::Own(cx.ids.fresh::<u128>());
    let record = StyleRecord::new(name, StyleBody::empty(cat.catalogue));
    styles::check_record(cx.doc, cat, &id, StyleLayer::Project, &record)?;
    let mut ops = vec![Op::SetStyle { layer: StyleLayer::Project, catalogue: cat.catalogue, id: id.clone(), before: None, after: Some(record) }];
    // The name goes on the list, and every accessory called so is then of that type (`styles::parttype::follow`).
    accessory.part_type = Some(PartType::Custom(own));
    if after != before {
        ops.push(Op::ModifyDevice { id: c, before, after });
    }
    Ok(Outcome::edit_then(format!("New part type {name}"), ops, move |doc: &Document| reply(doc, cat, &id, true)))
}

/// The answer naming type `id` of `cat` as it is in `doc`.
fn reply(doc: &Document, cat: &'static ecad_model::registry::styles::Catalogue, id: &StyleRef, changed: bool) -> CustomtypeReply {
    let row = ecad_model::registry::styles::row(doc, cat, id).unwrap_or(ecad_model::registry::styles::Row {
        name: id.text(),
        id: id.clone(),
        layer: ecad_model::registry::styles::Layer::Project,
        overridden: false,
    });
    CustomtypeReply { changed, values: style_row(doc, cat, &row, false) }
}

impl Generic for Customtype {
    const TITLE: &'static str = "Custom Type";

    fn run(p: CustomtypeParams, cx: &mut Cx<'_>) -> Result<Outcome<CustomtypeReply>, CmdError> {
        if let Some(c) = p.device {
            if p.cable.is_some() || p.wire.is_some() || p.end.is_some() || p.fields.is_some() {
                return Err(CmdError::input("Give `device`, `line` and `save_as` alone."));
            }
            return save_part_type(cx, c, p.line, p.save_as.as_deref());
        }
        cx.tag_high.catch_up(cx.ledger);
        let on = named(cx.doc, &p)?;
        let cat = on.catalogue();
        let mut inputs = field_inputs(p.fields);
        // What is typed of a wire's size is on the wire and in the line of that size, not among its type's fields.
        let mut of_line = Vec::new();
        if let On::Wire(_) = on {
            let (line, rest): (Vec<_>, Vec<_>) = inputs.into_iter().partition(|(k, _)| custom::WIRE_LINE.iter().any(|(key, _)| k == key));
            inputs = rest;
            of_line = line
                .into_iter()
                .map(|(k, v)| match v {
                    super::styles::FieldInput::Value(t) => (k, Some(t)),
                    super::styles::FieldInput::Clear => (k, None),
                })
                .collect();
        }
        let given = fields(cx.doc, cat, inputs)?;
        let mut steps = Steps { doc: cx.doc.clone(), ops: Vec::new() };
        // Its own record: a new one, or a copy of the one another object uses as well.
        let id = match on.values(cx.doc) {
            Some(id) if custom::uses(cx.doc, cat, &id) <= 1 => id,
            shared => {
                let record = shared.and_then(|id| ecad_model::objects::styles::record(cx.doc, StyleLayer::Project, cat.catalogue, &id));
                let body = record.map_or_else(|| StyleBody::empty(cat.catalogue), |r| r.body.clone());
                let mut ops = Vec::new();
                let id = custom::make(cx.ids, body, &mut ops);
                steps.add(ops)?;
                steps.give(cx, on, &id)?;
                id
            }
        };
        let record = |doc: &Document| {
            ecad_model::objects::styles::record(doc, StyleLayer::Project, cat.catalogue, &id)
                .cloned()
                .unwrap_or_else(|| StyleRecord::custom(StyleBody::empty(cat.catalogue)))
        };
        if !given.is_empty() {
            let after = styles::with_fields(cat, Some(&record(&steps.doc)), None, &given)?;
            steps.write(on, &id, after)?;
            // The cable's cores follow the ones typed here.
            steps.give(cx, on, &id)?;
        }
        if let On::Wire(w) = on
            && !of_line.is_empty()
        {
            let mut after = record(&steps.doc);
            if let StyleBody::Wire(body) = &mut after.body {
                let wire = custom::set_wire_line(&steps.doc, w, &of_line, body)?;
                steps.write(on, &id, after)?;
                steps.edit(cx, on, &CableInput::default(), |x| x.clone_from(&wire))?;
            }
        }
        let mut label = format!("Custom {}", cat.one.to_lowercase());
        if let Some(name) = p.save_as.as_deref().map(str::trim) {
            free_name(cx.doc, cat, name)?;
            // What the object says itself becomes the type's, and the object then takes it from there.
            let after = styles::with_fields(cat, Some(&record(&steps.doc)), Some(name), &own_values(&steps.doc, on))?;
            steps.write(on, &id, StyleRecord { kind: RecordKind::Listed, ..after })?;
            let mut cable = naming(on, &id);
            if let On::Cable(_) = on {
                (cable.cores, cable.shield, cable.supplied) = (Some(None), Some(None), Some(None));
                for (f, _) in CABLE_OWN.into_iter().skip(3) {
                    *cable.slot(f) = Some(None);
                }
            }
            steps.edit(cx, on, &cable, |_| ())?;
            label = format!("New {} {name}", cat.one.to_lowercase());
        }
        let changed = !steps.ops.is_empty();
        let done = move |doc: &Document| reply(doc, cat, &id, changed);
        if !changed {
            return Ok(Outcome::answer(done(cx.doc)));
        }
        Ok(Outcome::edit_then(label, steps.ops, done))
    }
}
