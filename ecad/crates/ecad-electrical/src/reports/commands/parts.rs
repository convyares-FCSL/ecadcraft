//! `partset`: a device's main part, in the one part shape ([`ecad_model::objects::parts::PartLine`]): who makes it
//! (manufacturer and manufacturer part number, both given), who it is bought from when decided (supplier and order
//! code), what it is in words, how many and in what unit, and the pack size.
//!
//! Every way of setting a main part (the inspector, an agent, a script) runs these rules. `setprop` on one field
//! (`maker`, `part_number`, `supplier`, `article_number`) edits that half of a part that has the other half
//! ([`field_edit`]); a half with nothing to pair it with is refused with a pointer here ([`MAIN_KEYS_MOVED`]).

use ecad_model::objects::devices::PartText;
use ecad_model::objects::loose_part::{ItemUnit, Qty};
use ecad_model::objects::parts::{PartLine, PartRef};
use ecad_model::{DeviceId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::nullable;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;

/// The refusal of a main-part `setprop` key.
pub const MAIN_KEYS_MOVED: &str = "A device's part is set with partset {device, made_by: {company, part_number}, bought_from: {company, part_number}, quantity, unit, pack}: the manufacturer and its part number together.";

/// The `setprop` keys a main part's fields had.
pub const MAIN_KEYS: [&str; 4] = [
    ecad_model::objects::devices::PART_NUMBER_KEY,
    ecad_model::objects::devices::MAKER_KEY,
    ecad_model::objects::devices::SUPPLIER_KEY,
    ecad_model::objects::devices::ARTICLE_KEY,
];

/// `setprop`'s edit of one main-part field `key` on device `c`: the same rules as `partset`, the other half of the
/// pair taken from the part. Clearing the maker or the part number clears the part; clearing the supplier or its
/// order code clears where it is bought.
///
/// # Errors
/// A half with no other half to pair it with ([`MAIN_KEYS_MOVED`]), and `partset`'s refusals.
pub fn field_edit(doc: &Document, c: DeviceId, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    use ecad_model::objects::devices::{ARTICLE_KEY, MAKER_KEY, PART_NUMBER_KEY, SUPPLIER_KEY};
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let value = value.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let main = d.main.as_deref();
    let pair = |company: Option<String>, part_number: Option<String>| match (company, part_number) {
        (Some(company), Some(part_number)) => Ok(Some(PartRefParams { company, part_number })),
        _ => Err(CmdError::refused(MAIN_KEYS_MOVED)),
    };
    let mut p = PartsetParams { device: c.hex(), ..Default::default() };
    match key {
        MAKER_KEY | PART_NUMBER_KEY if value.is_none() => p.made_by = Some(None),
        MAKER_KEY => p.made_by = Some(pair(value, main.map(|m| m.made_by.part_number.to_string()))?),
        PART_NUMBER_KEY => p.made_by = Some(pair(main.map(|m| m.made_by.company.to_string()), value)?),
        SUPPLIER_KEY | ARTICLE_KEY if value.is_none() => p.bought_from = Some(None),
        SUPPLIER_KEY => p.bought_from = Some(pair(value, d.article_number().map(str::to_string))?),
        _ => p.bought_from = Some(pair(d.supplier().map(str::to_string), value)?),
    }
    if main.is_none() && p.made_by.is_none() {
        return Err(CmdError::refused(MAIN_KEYS_MOVED));
    }
    let after = planned_main(doc, c, &p)?;
    if d.main.as_deref() == after.as_ref() {
        return Ok(None);
    }
    let mut next = d.clone();
    next.main = after.map(Box::new);
    Ok(Some(Op::ModifyDevice { id: c, before: d.clone(), after: next }))
}

/// A company's code for an item, as given.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PartRefParams {
    /// The company: the manufacturer, or the supplier.
    pub company: String,
    /// Its code for the item: the manufacturer part number, or the supplier's order code.
    pub part_number: String,
}

/// `partset`'s parameters.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PartsetParams {
    /// The device, by id or tag.
    pub device: String,
    /// Who makes it (null: no part chosen yet, which clears the whole part).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub made_by: Option<Option<PartRefParams>>,
    /// Who it is bought from (null clears it).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub bought_from: Option<Option<PartRefParams>>,
    /// What it is, in words (null clears it: the device's description is shown).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<String>>,
    /// How many (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<String>,
    /// pcs (default) or m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Pieces per pack, when bought in packs (null clears it).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack: Option<Option<u32>>,
}

/// `partset`'s answer.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct PartsetReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The device.
    pub device: DeviceId,
    /// Its main part after the change (absent: none chosen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<serde_json::Value>,
}

impl Reply for PartsetReply {}

/// `partset`: a device's main part.
pub enum Partset {}
impl Request for Partset {
    const ID: &'static str = "partset";
    type Params = PartsetParams;
    type Reply = PartsetReply;
}

fn text(field: &str, v: &str) -> Result<PartText, CmdError> {
    PartText::new(v).map_err(|e| CmdError::refused(format!("The {field} is refused ({e}): one line of at most 64 characters.")))
}

fn part_ref(what: &str, p: &PartRefParams) -> Result<PartRef, CmdError> {
    Ok(PartRef { company: text(&format!("{what} company"), &p.company)?, part_number: text(&format!("{what} part number"), &p.part_number)? })
}

/// Device `c`'s main part after `p`, or the refusal in words.
///
/// # Errors
/// No such device; a company or code that is empty or too long; a fuller part with no manufacturer; a quantity, unit
/// or pack that does not read.
pub fn planned_main(doc: &Document, c: DeviceId, p: &PartsetParams) -> Result<Option<PartLine>, CmdError> {
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let before = d.main.as_deref().cloned();
    let made_by = match &p.made_by {
        Some(None) => return Ok(None),
        Some(Some(m)) => Some(part_ref("manufacturer", m)?),
        None => before.as_ref().map(|b| b.made_by.clone()),
    };
    let Some(made_by) = made_by else {
        return Err(CmdError::refused("A part needs its manufacturer and manufacturer part number first: made_by {company, part_number}."));
    };
    let mut line = before.unwrap_or_else(|| PartLine::one(made_by.clone()));
    line.made_by = made_by;
    if let Some(b) = &p.bought_from {
        line.bought_from = b.as_ref().map(|b| part_ref("supplier", b)).transpose()?;
    }
    if let Some(t) = &p.description {
        line.description = t.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(|t| text("description", t)).transpose()?;
    }
    if let Some(u) = &p.unit {
        line.unit = <ItemUnit as ecad_model::Word>::parse(u.trim()).ok_or_else(|| CmdError::refused("`unit` is pcs or m."))?;
    }
    if let Some(q) = &p.quantity {
        line.quantity = Qty::parse(q.trim()).ok_or_else(|| CmdError::refused("`quantity` is a number more than 0, at most 9999."))?;
    }
    if let Some(k) = p.pack {
        line.pack = k.map(|n| std::num::NonZeroU32::new(n).ok_or_else(|| CmdError::refused("A pack holds at least 1 piece."))).transpose()?;
    }
    if let Some(why) = line.problem() {
        return Err(CmdError::refused(format!("The part is refused: {why}.")));
    }
    Ok(Some(line))
}

impl Generic for Partset {
    const TITLE: &'static str = "Part";

    fn run(p: PartsetParams, cx: &mut Cx<'_>) -> Result<Outcome<PartsetReply>, CmdError> {
        let c = crate::devices::tags::device_named(cx.doc, &p.device)?;
        let main = planned_main(cx.doc, c, &p)?;
        let before = cx.doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
        let shown = main.as_ref().and_then(|m| serde_json::to_value(m).ok());
        if before.main.as_deref() == main.as_ref() {
            return Ok(Outcome::answer(PartsetReply { changed: false, device: c, main: shown }));
        }
        let mut after = before.clone();
        after.main = main.map(Box::new);
        let ops = vec![Op::ModifyDevice { id: c, before: before.clone(), after }];
        Ok(Outcome::edit("Part", ops, PartsetReply { changed: true, device: c, main: shown }))
    }
}
