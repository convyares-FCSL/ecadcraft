//! `customtype`: the values typed for one cable, wire or gland (**Custom**), and **Save as type**.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_model::objects::styles::{RecordKind, StyleBody, StyleRecord, is_name};
use ecad_model::{Document, Op, StyleLayer, StyleRef, WireId};

use crate::cables::commands::cables::{CableInput, cable_named, edit_ops};
use crate::cables::{CableField, Side};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::styles::commands::styles::{FieldParam, StyleRow, field_inputs, fields, style_row};
use crate::styles::custom::{self, On};
use crate::styles::{self, cable};

/// The refusal of a type named by the word that picks **Custom**.
pub(crate) const RESERVED: &str = "Custom is the choice for values typed on one cable, wire or gland; choose another name.";

/// The own values of one cable, one wire, or the gland at one end of a cable (**Custom** on their lists), instead of a
/// type from the list. Name one of `wire`, `cable`, or `cable` with `end`. It becomes Custom when it is not yet, with
/// nothing filled in. What is blank gives no result where it would be used; no check asks for it. `save_as` keeps the
/// values as a named type on the list, which it then uses.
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
    /// The values to set, by the keys `styles` lists for a cable type, wire type or gland type; null clears one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, Option<FieldParam>>>,
    /// **Save as type**: the name the values are kept under on the list. A size, colour, core count, shield or part
    /// typed on the cable or wire itself goes with them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_as: Option<String>,
}

ecad_model::word_enum! {
    /// An end of a cable.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum EndWord {
        /// The cabinet end.
        From,
        /// The field end.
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
const CABLE_OWN: [(CableField, &str); 9] = [
    (CableField::Cores, cable::TYPE_CORES),
    (CableField::Shield, cable::TYPE_SHIELD),
    (CableField::Supplied, cable::TYPE_SUPPLIED),
    (CableField::Maker, "maker"),
    (CableField::PartNumber, "part_number"),
    (CableField::Supplier, "supplier"),
    (CableField::ArticleNumber, "article_number"),
    (CableField::Pack, "pack"),
    (CableField::OnBom, "on_bom"),
];

/// What `on` says itself of what its type says too, by the type's keys.
fn own_values(doc: &Document, on: On) -> Vec<(String, Option<String>)> {
    let own: Vec<(&str, Option<String>)> = match on {
        On::Cable(k) => CABLE_OWN.into_iter().map(|(f, key)| (key, crate::cables::read(doc, k, f))).collect(),
        On::Gland(..) => Vec::new(),
        On::Wire(w) => doc
            .wires()
            .get(&w)
            .map_or_else(Vec::new, |w| vec![("size", w.size.map(|s| s.to_string())), ("colours", w.colours.as_ref().map(ToString::to_string))]),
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
        _ => Err(CmdError::input("Give one of `wire`, `cable`, or `cable` with `end`.")),
    }
}

impl Generic for Customtype {
    const TITLE: &'static str = "Custom Type";

    fn run(p: CustomtypeParams, cx: &mut Cx<'_>) -> Result<Outcome<CustomtypeReply>, CmdError> {
        cx.tag_high.catch_up(cx.ledger);
        let on = named(cx.doc, &p)?;
        let cat = on.catalogue();
        let given = fields(cx.doc, cat, field_inputs(p.fields))?;
        if cat.catalogue == ecad_model::StyleCatalogue::Wire && given.iter().any(|(k, _)| k == "potential") {
            return Err(CmdError::refused("A wire's own values are no potential's default; save them as a type first."));
        }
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
        let mut label = format!("Custom {}", cat.one.to_lowercase());
        if let Some(name) = p.save_as.as_deref().map(str::trim) {
            if !is_name(name) {
                return Err(CmdError::refused(super::styles::STYLE_NEEDS_NAME));
            }
            if custom::is_word(name) {
                return Err(CmdError::refused(RESERVED));
            }
            if !ecad_model::registry::styles::called(cx.doc, cat, name).is_empty() {
                return Err(CmdError::refused(format!("A {} is already called {name:?}; choose another name.", cat.one.to_lowercase())));
            }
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
            steps.edit(cx, on, &cable, |w| (w.size, w.colours) = (None, None))?;
            label = format!("New {} {name}", cat.one.to_lowercase());
        }
        let changed = !steps.ops.is_empty();
        let done = move |doc: &Document| {
            let row = ecad_model::registry::styles::row(doc, cat, &id).unwrap_or(ecad_model::registry::styles::Row {
                name: id.text(),
                id: id.clone(),
                layer: ecad_model::registry::styles::Layer::Project,
                overridden: false,
            });
            CustomtypeReply { changed, values: style_row(doc, cat, &row, false) }
        };
        if !changed {
            return Ok(Outcome::answer(done(cx.doc)));
        }
        Ok(Outcome::edit_then(label, steps.ops, done))
    }
}
