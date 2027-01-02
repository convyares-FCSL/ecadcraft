//! `wiresize`: one size of a wire type, and the figures of it.
//!
//! A type's sizes are a list, so a size is set here and not among the type's fields. What a line holds:
//! [`ecad_model::objects::styles::wire_sizes`].

use ecad_model::geometry::units::{Amps, KgPerKm, Mm, OhmsPerKm};
use ecad_model::objects::devices::reading::decimal;
use ecad_model::objects::parts::PartLine;
use ecad_model::objects::styles::wire_sizes::{SizeColour, SizeLine};
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{Op, StyleCatalogue, StyleLayer};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Said, TextOrNumber, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::styles::{self, wire};

/// Adds a size to a wire type, or changes its line: the colours it is sold in, each with its part number, and its figures.
/// What is left out stays; null clears it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WiresizeParams {
    /// The wire type, by name or ID.
    pub wire_type: String,
    /// The size: mm², AWG or kcmil (`2.5`, `14 AWG`, `250 kcmil`). 14 AWG and 2.5 mm² are two sizes.
    pub size: TextOrNumber,
    /// Every colour it is used in, in order: the whole list, in place of the one there was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colours: Option<Vec<SizeColourParam>>,
    /// The current it carries, in amperes, as the type's `amps_are` says.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub amps: Option<Option<TextOrNumber>>,
    /// Its resistance at 20 °C, in Ω/km.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub resistance: Option<Option<TextOrNumber>>,
    /// Its diameter over the insulation, in mm.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub outside_diameter: Option<Option<TextOrNumber>>,
    /// What it weighs, in kg/km.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub weight: Option<Option<TextOrNumber>>,
    /// The copper in it, in kg/km.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub copper: Option<Option<TextOrNumber>>,
    /// The web address of this size's own data sheet, where it is not the type's.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<Option<String>>,
    /// The ferrule at each end of it that lands on a point.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub ferrule: Option<Option<FerruleParam>>,
    /// true: takes the size out of the type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<bool>,
    /// Project (default) or standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<Said<StyleLayer>>,
}

/// One colour a size is sold in.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SizeColourParam {
    /// The colour (`BK`, `GN/YE`, `Dark blue`).
    pub colour: String,
    /// The part number of this size in this colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
    /// The number the type's supplier has for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<String>,
}

/// A ferrule: what is left out stays, null clears it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FerruleParam {
    /// The company that makes it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<Option<String>>,
    /// The manufacturer's number for it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<Option<String>>,
    /// The company it is bought from.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier: Option<Option<String>>,
    /// The supplier's number for it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<Option<String>>,
    /// What it is, in words.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<String>>,
    /// The web address of the manufacturer's page about it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<Option<String>>,
    /// The web address of the company's own place for it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub link: Option<Option<String>>,
    /// The sizes it is sold in (`100, 500`).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack_size: Option<Option<TextOrNumber>>,
    /// The sizes of wire it takes (`0.5-1`, `20-18 AWG`).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub wire_sizes: Option<Option<TextOrNumber>>,
}

/// `wiresize`'s answer.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WiresizeReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The wire type's ID.
    pub wire_type: String,
    /// The size's line as it is stored now; left out when it was taken away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<serde_json::Value>,
}
impl Reply for WiresizeReply {}

/// `wiresize`: one size of a wire type.
pub enum Wiresize {}
impl Request for Wiresize {
    const ID: &'static str = "wiresize";
    type Params = WiresizeParams;
    type Reply = WiresizeReply;
}

/// A figure as typed, with or without its unit.
fn figure(name: &str, unit: &str, given: Option<&TextOrNumber>) -> Result<Option<f64>, CmdError> {
    let Some(text) = given.map(TextOrNumber::text).filter(|t| !t.trim().is_empty()) else { return Ok(None) };
    let bare = text.trim();
    let bare = bare.strip_suffix(unit).unwrap_or(bare);
    decimal(bare).filter(|x| *x > 0.0).map(Some).ok_or_else(|| CmdError::refused(format!("{name} is a number above 0 in {unit}, not {text:?}.")))
}

impl FerruleParam {
    /// `line` with what is given set on it; `None` when nothing is left.
    pub(crate) fn on(&self, line: Option<&PartLine>) -> Result<Option<PartLine>, CmdError> {
        let text = |t: &Option<Option<TextOrNumber>>| t.as_ref().map(|t| t.as_ref().map(TextOrNumber::text));
        let given = [
            ("manufacturer", self.manufacturer.clone()),
            ("manufacturer_part_no", self.manufacturer_part_no.clone()),
            ("supplier", self.supplier.clone()),
            ("supplier_part_no", self.supplier_part_no.clone()),
            ("description", self.description.clone()),
            ("datasheet", self.datasheet.clone()),
            ("link", self.link.clone()),
            ("pack_size", text(&self.pack_size)),
            ("wire_sizes", text(&self.wire_sizes)),
        ];
        let mut out = line.cloned().unwrap_or_default();
        for (key, value) in given.iter().filter_map(|(k, v)| Some((*k, v.as_ref()?))) {
            out = crate::reports::commands::parts::with_field(&out, key, value.as_deref())?;
        }
        Ok((!out.is_blank()).then_some(out))
    }
}

/// `line` with what `p` gives set on it.
fn edited(mut line: SizeLine, p: &WiresizeParams) -> Result<SizeLine, CmdError> {
    if let Some(all) = &p.colours {
        let mut colours = Vec::new();
        for c in all {
            let number = |no: &Option<String>| {
                let no = no.as_deref().map(str::trim).filter(|t| !t.is_empty());
                no.map(ecad_model::naming::text::Text::new).transpose().map_err(|e| CmdError::refused(format!("{e}.")))
            };
            colours.push(SizeColour {
                colours: Colours::parse(&c.colour).ok_or_else(|| CmdError::refused(format!("{:?} is no wire colour.", c.colour)))?,
                manufacturer_part_no: number(&c.manufacturer_part_no)?,
                supplier_part_no: number(&c.supplier_part_no)?,
            });
        }
        line.colours = colours;
    }
    if let Some(v) = &p.amps {
        let most = crate::devices::ratings::parse::MAX_AMPS;
        line.amps = figure("The current", "A", v.as_ref())?.map(Amps);
        if line.amps.is_some_and(|a| a.0 > most) {
            return Err(CmdError::refused(format!("The current is at most {most} A.")));
        }
    }
    if let Some(v) = &p.resistance {
        line.resistance = figure("The resistance", "Ω/km", v.as_ref())?.map(OhmsPerKm);
    }
    if let Some(v) = &p.outside_diameter {
        line.outside_diameter = figure("The outside diameter", "mm", v.as_ref())?.map(Mm);
    }
    if let Some(v) = &p.weight {
        line.weight = figure("The weight", "kg/km", v.as_ref())?.map(KgPerKm);
    }
    if let Some(v) = &p.copper {
        line.copper = figure("The copper", "kg/km", v.as_ref())?.map(KgPerKm);
    }
    if let Some(v) = &p.datasheet {
        line.datasheet = crate::reports::commands::parts::web_address(ecad_model::objects::parts::DATASHEET, v.as_deref())?;
    }
    match &p.ferrule {
        Some(Some(f)) => line.ferrule = f.on(line.ferrule.as_ref())?,
        Some(None) => line.ferrule = None,
        None => {}
    }
    Ok(line)
}

impl Generic for Wiresize {
    const TITLE: &'static str = "Wire Size";

    fn run(p: WiresizeParams, cx: &mut Cx<'_>) -> Result<Outcome<WiresizeReply>, CmdError> {
        let doc = cx.doc;
        let id = styles::find(doc, &wire::CATALOGUE, &p.wire_type)?;
        let typed = p.size.text();
        let size =
            WireSize::parse(&typed).ok_or_else(|| CmdError::refused(format!("{typed:?} is not a wire size, such as 2.5, 14 AWG or 250 kcmil.")))?;
        let layer = super::styles::layer(doc, p.layer.as_ref().map(|l| l.0))?;
        let name = ecad_model::registry::styles::name(doc, &wire::CATALOGUE, &id);
        let before = ecad_model::registry::styles::record(doc, layer, StyleCatalogue::Wire, &id).cloned();
        let mut after = before.clone().unwrap_or_else(|| StyleRecord::empty(StyleCatalogue::Wire));
        let StyleBody::Wire(body) = &mut after.body else { return Err(CmdError::refused(format!("{name} is no wire type."))) };
        let line = if p.remove == Some(true) {
            if !body.sizes.remove(size) {
                return Err(CmdError::refused(format!("{name} has no size {size} of its own to take out.")));
            }
            None
        } else {
            // A size the type has from its standard or built in starts as it is there.
            let line = edited(wire::size_line(doc, &id, size).unwrap_or_else(|| SizeLine::new(size)), &p)?;
            body.sizes.put(line.clone()).map_err(|e| CmdError::refused(format!("{name}: {e}.")))?;
            Some(line)
        };
        styles::check_record(doc, &wire::CATALOGUE, &id, layer, &after)?;
        let after = Some(after).filter(|r| !r.body.is_empty() || r.name.is_some());
        let changed = after != before;
        let ops = if changed { vec![Op::SetStyle { layer, catalogue: StyleCatalogue::Wire, id: id.clone(), before, after }] } else { Vec::new() };
        let reply = WiresizeReply { changed, wire_type: id.text(), line: line.and_then(|l| serde_json::to_value(l).ok()) };
        let label = if p.remove == Some(true) { format!("Take {size} out of wire type {name}") } else { format!("Wire type {name}: {size}") };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}
