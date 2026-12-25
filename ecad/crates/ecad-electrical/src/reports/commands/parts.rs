//! `partset`: a device's main part, in the one part shape ([`ecad_model::objects::parts::PartLine`]): who makes it
//! (manufacturer and manufacturer part number), who it is bought from (supplier and order code), what it is in
//! words, how many and in what unit, and the pack sizes. Every field may be blank: whether a part is complete is a
//! Check (the project's Required fields), never a refusal.
//!
//! Every way of setting a main part (the inspector, an agent, a script) runs these rules: `setprop` on one field
//! (`maker`, `part_number`, `supplier`, `article_number`) sets that field ([`field_edit`]).

use ecad_model::naming::text::Text;
use ecad_model::objects::loose_part::{ItemUnit, Qty};
use ecad_model::objects::parts::{PartLine, PartRef};
use ecad_model::{DeviceId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{TextOrNumber, nullable};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;

/// The `setprop` keys a main part's fields had.
pub const MAIN_KEYS: [&str; 4] = [
    ecad_model::objects::devices::PART_NUMBER_KEY,
    ecad_model::objects::devices::MAKER_KEY,
    ecad_model::objects::devices::SUPPLIER_KEY,
    ecad_model::objects::devices::ARTICLE_KEY,
];

/// `setprop`'s edit of one main-part field `key` on device `c`: that field set (or cleared), the rest of the part
/// kept; a device with no part gets one holding just that field.
///
/// # Errors
/// `partset`'s refusals (text too long or with a hidden character).
pub fn field_edit(doc: &Document, c: DeviceId, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    use ecad_model::objects::devices::{ARTICLE_KEY, MAKER_KEY, PART_NUMBER_KEY, SUPPLIER_KEY};
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let v = Some(value.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string));
    let mut p = PartsetParams { device: c.hex(), ..Default::default() };
    let made = |company, part_number| Some(Some(PartRefParams { company, part_number }));
    match key {
        MAKER_KEY => p.made_by = made(v, None),
        PART_NUMBER_KEY => p.made_by = made(None, v),
        SUPPLIER_KEY => p.bought_from = made(v, None),
        ARTICLE_KEY => p.bought_from = made(None, v),
        _ => return Ok(None),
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
    /// The company: the manufacturer, or the supplier (absent: kept; null: cleared).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub company: Option<Option<String>>,
    /// Its code for the item: the manufacturer part number, or the supplier's order code (absent: kept; null: cleared).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub part_number: Option<Option<String>>,
}

/// `partset`'s parameters.
///
/// A device has one main part: every call edits that one line, so a second call changes it and never adds another.
/// More part lines (an auxiliary contact block, a mounting kit, fuse inserts) are accessories, added with `partline`
/// `{device, add: {…}}`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PartsetParams {
    /// The device, by id or tag. A connector's half (-X10.P) has a part of its own, counted in pieces.
    pub device: String,
    /// True clears the whole part (no part chosen yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<bool>,
    /// Who makes it: the fields given are set (null clears both).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub made_by: Option<Option<PartRefParams>>,
    /// Who it is bought from: the fields given are set (null clears both).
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
    /// The sizes it is sold in, `10` or `1, 5, 10` (null clears them).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack: Option<Option<TextOrNumber>>,
    /// Where the BOM lists it: `listed`, `consumables` or `left_out` (null: with the parts; a busbar with the Consumables).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<Option<ecad_model::objects::parts::OnBom>>,
    /// The length one piece is sold in, in metres: the BOM then buys whole pieces (unit m only; null clears it).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub stock_length: Option<Option<TextOrNumber>>,
    /// The contacts it has, as `setprop contacts` takes them (`3P+1NO`, `13/14 NO`): the device's, with what its accessories
    /// bring, while no list is typed on the device itself (null clears them).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub contacts: Option<Option<String>>,
}

/// `partset`'s answer.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct PartsetReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The device.
    pub device: DeviceId,
    /// Its main part after the change, or the half's when a connector's half was named (absent: none chosen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<serde_json::Value>,
    /// How many accessories (further part lines) it has.
    pub accessories: usize,
    /// What was done, in words, and how to add another part line.
    pub message: String,
}

impl Reply for PartsetReply {}

/// `partset`: a device's main part.
pub enum Partset {}
impl Request for Partset {
    const ID: &'static str = "partset";
    type Params = PartsetParams;
    type Reply = PartsetReply;
}

fn text<const N: usize>(field: &str, v: Option<&str>) -> Result<Option<Text<N>>, CmdError> {
    v.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| Text::new(v).map_err(|e| CmdError::refused(format!("The {field} is refused ({e}): one line of at most {N} characters."))))
        .transpose()
}

/// `before` with the halves `p` gives set: null clears both, an absent half is kept.
fn part_ref(what: &str, before: Option<&PartRef>, p: Option<&PartRefParams>) -> Result<Option<PartRef>, CmdError> {
    let Some(p) = p else { return Ok(None) };
    let mut r = before.cloned().unwrap_or(PartRef { company: None, part_number: None });
    if let Some(c) = &p.company {
        r.company = text(&format!("{what} company"), c.as_deref())?;
    }
    if let Some(n) = &p.part_number {
        r.part_number = text(&format!("{what} part number"), n.as_deref())?;
    }
    Ok((!r.is_blank()).then_some(r))
}

/// Device `c`'s main part after `p`, or the refusal in words.
///
/// # Errors
/// No such device, or what [`edited`] refuses.
pub fn planned_main(doc: &Document, c: DeviceId, p: &PartsetParams) -> Result<Option<PartLine>, CmdError> {
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let who = || crate::devices::tags::tag_words(doc, c);
    let mut line = edited(d.main.as_deref().cloned().unwrap_or_default(), p)?;
    if let Some(t) = &p.contacts {
        line.contacts = crate::references::devices::parse::part_contacts(d, &who(), t.as_deref())?;
    }
    if line.counted_in() == ItemUnit::Metres && d.device_type.as_strip().is_some() {
        return Err(CmdError::refused(format!("{}'s terminals are counted in pieces.", who())));
    }
    Ok((!line.is_blank()).then_some(line))
}

/// `line` with the field a command calls `key` set to `value` (`None`: cleared). `key` is one of
/// [`crate::connectors::HALF_FIELDS`].
///
/// # Errors
/// As [`edited`].
pub(crate) fn with_field(line: &PartLine, key: &str, value: Option<&str>) -> Result<PartLine, CmdError> {
    use ecad_model::objects::devices::{ARTICLE_KEY, DESCRIPTION_KEY, MAKER_KEY, PART_NUMBER_KEY, SUPPLIER_KEY};
    let own = || Some(value.map(str::to_string));
    let code = |company, part_number| Some(Some(PartRefParams { company, part_number }));
    let mut p = PartsetParams::default();
    match key {
        MAKER_KEY => p.made_by = code(own(), None),
        PART_NUMBER_KEY => p.made_by = code(None, own()),
        SUPPLIER_KEY => p.bought_from = code(own(), None),
        ARTICLE_KEY => p.bought_from = code(None, own()),
        DESCRIPTION_KEY => p.description = own(),
        "qty" => p.quantity = Some(value.unwrap_or("1").to_string()),
        "pack" => p.pack = Some(value.map(|v| TextOrNumber::Text(v.to_string()))),
        "on_bom" => p.on_bom = Some(value.map(crate::reports::bom::parse_on_bom).transpose()?),
        _ => {}
    }
    edited(line.clone(), &p)
}

/// `line` after `p`: the one way a part's fields are set, a main part's and a connector half's.
///
/// # Errors
/// A company or code that is too long or holds a hidden character; a quantity, unit or pack that does not read.
fn edited(mut line: PartLine, p: &PartsetParams) -> Result<PartLine, CmdError> {
    if p.remove == Some(true) {
        return Ok(PartLine::default());
    }
    if let Some(m) = &p.made_by {
        line.made_by = part_ref("manufacturer", line.made_by.as_ref(), m.as_ref())?;
    }
    if let Some(b) = &p.bought_from {
        line.bought_from = part_ref("supplier", line.bought_from.as_ref(), b.as_ref())?;
    }
    if let Some(t) = &p.description {
        line.description = text("description", t.as_deref())?;
    }
    if let Some(u) = &p.unit {
        line.unit = Some(<ItemUnit as ecad_model::Word>::parse(u.trim()).ok_or_else(|| CmdError::refused("`unit` is pcs or m."))?);
    }
    if let Some(q) = &p.quantity {
        line.quantity = Some(Qty::parse(q.trim()).ok_or_else(|| CmdError::refused("`quantity` is a number more than 0, at most 9999."))?);
    }
    if let Some(k) = &p.pack {
        line.packs = crate::reports::bom::parse_packs(&k.as_ref().map(TextOrNumber::text).unwrap_or_default())?;
    }
    if let Some(t) = p.on_bom {
        line.on_bom = t;
    }
    if let Some(l) = &p.stock_length {
        let text = l.as_ref().map(TextOrNumber::text).filter(|t| !t.trim().is_empty());
        if text.is_some() && line.counted_in() != ItemUnit::Metres {
            return Err(CmdError::refused(crate::reports::bom::STOCK_NEEDS_METRES));
        }
        line.stock_length = text.map(|t| crate::reports::bom::parse_stock_length(&t)).transpose()?.map(|q| Qty(q.0));
    }
    if let Some(why) = line.problem() {
        return Err(CmdError::refused(format!("The part is refused: {why}.")));
    }
    Ok(line)
}

/// `partset` of half `side` of connector `c`: that half's part, the other half and the connector's own part kept.
fn half_part(doc: &Document, c: DeviceId, side: crate::symbols::Side, p: &PartsetParams) -> Result<Outcome<PartsetReply>, CmdError> {
    let tag = crate::connectors::half_tag(doc, c, side);
    let before = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let mut after = before.clone();
    let ecad_model::DeviceType::Connector(x) = &mut after.device_type else {
        return Err(CmdError::refused(format!("{tag} is not a connector's half.")));
    };
    let half = x.half_mut(side == crate::symbols::Side::Plug);
    if p.contacts.as_ref().is_some_and(Option::is_some) {
        return Err(CmdError::refused(format!("{tag} has no contacts.")));
    }
    *half = edited(half.clone(), p)?;
    if half.counted_in() == ItemUnit::Metres {
        return Err(CmdError::refused(format!("{tag} is counted in pieces.")));
    }
    let main = (!half.is_blank()).then(|| serde_json::to_value(&*half).ok()).flatten();
    let changed = after != *before;
    let message = format!("{tag}'s part {}.", if changed { "set" } else { "unchanged" });
    let reply = PartsetReply { changed, device: c, main, accessories: before.accessories.len(), message };
    Ok(match changed {
        false => Outcome::answer(reply),
        true => Outcome::edit("Part", vec![Op::ModifyDevice { id: c, before: before.clone(), after }], reply),
    })
}

impl Generic for Partset {
    const TITLE: &'static str = "Part";

    fn run(p: PartsetParams, cx: &mut Cx<'_>) -> Result<Outcome<PartsetReply>, CmdError> {
        let of = crate::devices::tags::device_or_half_named(cx.doc, &p.device)?;
        if let Some(half) = of.half {
            return half_part(cx.doc, of.device, half.into(), &p);
        }
        let c = of.device;
        let main = planned_main(cx.doc, c, &p)?;
        let before = cx.doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
        let shown = main.as_ref().and_then(|m| serde_json::to_value(m).ok());
        let accessories = before.accessories.len();
        let tag = crate::devices::tags::tag_words(cx.doc, c);
        let done = if before.main.as_deref() == main.as_ref() { "unchanged" } else { "set" };
        let message = format!(
            "{tag}'s main part {done} (accessories: {accessories}). A device has one main part; add another part line with \
             partline {{\"device\": \"{}\", \"add\": {{…}}}}.",
            c.hex()
        );
        let reply = |changed| PartsetReply { changed, device: c, main: shown, accessories, message };
        if before.main.as_deref() == main.as_ref() {
            return Ok(Outcome::answer(reply(false)));
        }
        let mut after = before.clone();
        after.main = main.map(Box::new);
        crate::references::devices::parse::parts_fit(&after, &tag)?;
        let ops = vec![Op::ModifyDevice { id: c, before: before.clone(), after }];
        Ok(Outcome::edit("Part", ops, reply(true)))
    }
}
