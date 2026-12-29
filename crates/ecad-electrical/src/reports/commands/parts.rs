//! `partset`: a device's main part, in the one part shape ([`ecad_model::objects::parts::PartLine`]): who makes it
//! (manufacturer and manufacturer part number), who it is bought from (supplier and supplier part number), what it is in
//! words, how many and in what unit, and the pack sizes. Every field may be blank: whether a part is complete is a
//! Check (the project's Required fields), never a refusal.
//!
//! Every way of setting a main part (the inspector, an agent, a script) runs these rules: `setprop` on one field
//! (`manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`, `datasheet`, `link`) sets that field ([`field_edit`]).

use ecad_model::naming::text::Text;
use ecad_model::naming::web::WebAddress;
use ecad_model::objects::loose_part::{ItemUnit, Qty};
use ecad_model::objects::parts::{DATASHEET, LINK, PartLine};
use ecad_model::{DeviceId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{TextOrNumber, nullable};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;

/// The `setprop` keys a main part's fields had.
pub const MAIN_KEYS: [&str; 6] = [
    ecad_model::objects::devices::MANUFACTURER_PART_NO_KEY,
    ecad_model::objects::devices::MANUFACTURER_KEY,
    ecad_model::objects::devices::SUPPLIER_KEY,
    ecad_model::objects::devices::SUPPLIER_PART_NO_KEY,
    ecad_model::objects::devices::DATASHEET_KEY,
    ecad_model::objects::devices::LINK_KEY,
];

/// `setprop`'s edit of one main-part field `key` on device `c`: that field set (or cleared), the rest of the part
/// kept; a device with no part gets one holding just that field.
///
/// # Errors
/// `partset`'s refusals (text too long or with a hidden character).
pub fn field_edit(doc: &Document, c: DeviceId, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    use ecad_model::objects::devices::{DATASHEET_KEY, LINK_KEY, MANUFACTURER_KEY, MANUFACTURER_PART_NO_KEY, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY};
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let v = Some(value.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string));
    let mut p = PartsetParams { device: c.hex(), ..Default::default() };
    match key {
        MANUFACTURER_KEY => p.manufacturer = v,
        MANUFACTURER_PART_NO_KEY => p.manufacturer_part_no = v,
        SUPPLIER_KEY => p.supplier = v,
        SUPPLIER_PART_NO_KEY => p.supplier_part_no = v,
        DATASHEET_KEY => p.datasheet = v,
        LINK_KEY => p.link = v,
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
    /// The company that makes it (absent: kept; null: cleared).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<Option<String>>,
    /// The manufacturer's number for it (absent: kept; null: cleared).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<Option<String>>,
    /// The company it is bought from (absent: kept; null: cleared).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier: Option<Option<String>>,
    /// The supplier's number for it, which it is ordered by (absent: kept; null: cleared).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<Option<String>>,
    /// What it is, in words (null clears it: the device's description is shown).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<String>>,
    /// The web address of the manufacturer's page or document about it, http:// or https:// (absent: kept; null: cleared).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<Option<String>>,
    /// The web address of the company's own place for it, http:// or https:// (absent: kept; null: cleared).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub link: Option<Option<String>>,
    /// How many (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qty: Option<String>,
    /// each (default) or m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The sizes it is sold in, `10` or `1, 5, 10` (null clears them).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack_size: Option<Option<TextOrNumber>>,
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
    /// The sizes of wire its own terminals take, `0.14-4`, `26-12 AWG` or both with a comma between (null clears them).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub wire_sizes: Option<Option<String>>,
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

/// The web address typed in `field` (blank: none).
///
/// # Errors
/// Anything but an `http://` or `https://` address, in words.
pub(crate) fn web_address(field: &str, v: Option<&str>) -> Result<Option<WebAddress>, CmdError> {
    v.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| WebAddress::new(v).map_err(|e| CmdError::refused(format!("{field} is refused: {e}."))))
        .transpose()
}

/// Refuses a part for a node, which is a collection of slots and is not bought.
///
/// # Errors
/// `c` is a PLC node.
pub(crate) fn node_takes_no_part(doc: &Document, c: DeviceId) -> Result<(), CmdError> {
    if crate::plc::edit::node_of(doc, c).is_none() {
        return Ok(());
    }
    let who = crate::devices::tags::tag_words(doc, c);
    Err(CmdError::refused(format!("{who} is a PLC node, which has no part of its own. Set the part on the slot: the CPU, the coupler or the I/O.")))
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
    if !line.is_blank() {
        node_takes_no_part(doc, c)?;
    }
    Ok((!line.is_blank()).then_some(line))
}

/// `line` with the field a command calls `key` set to `value` (`None`: cleared). `key` is one of
/// [`crate::connectors::HALF_FIELDS`].
///
/// # Errors
/// As [`edited`].
pub(crate) fn with_field(line: &PartLine, key: &str, value: Option<&str>) -> Result<PartLine, CmdError> {
    use ecad_model::objects::devices::{
        DATASHEET_KEY, DESCRIPTION_KEY, LINK_KEY, MANUFACTURER_KEY, MANUFACTURER_PART_NO_KEY, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY,
    };
    let own = || Some(value.map(str::to_string));
    let mut p = PartsetParams::default();
    match key {
        MANUFACTURER_KEY => p.manufacturer = own(),
        MANUFACTURER_PART_NO_KEY => p.manufacturer_part_no = own(),
        SUPPLIER_KEY => p.supplier = own(),
        SUPPLIER_PART_NO_KEY => p.supplier_part_no = own(),
        DESCRIPTION_KEY => p.description = own(),
        DATASHEET_KEY => p.datasheet = own(),
        LINK_KEY => p.link = own(),
        "qty" => p.qty = Some(value.unwrap_or("1").to_string()),
        "pack_size" => p.pack_size = Some(value.map(|v| TextOrNumber::Text(v.to_string()))),
        "on_bom" => p.on_bom = Some(value.map(crate::reports::bom::parse_on_bom).transpose()?),
        "wire_sizes" => p.wire_sizes = own(),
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
    if let Some(t) = &p.manufacturer {
        line.manufacturer = text("manufacturer", t.as_deref())?;
    }
    if let Some(t) = &p.manufacturer_part_no {
        line.manufacturer_part_no = text("manufacturer part number", t.as_deref())?;
    }
    if let Some(t) = &p.supplier {
        line.supplier = text("supplier", t.as_deref())?;
    }
    if let Some(t) = &p.supplier_part_no {
        line.supplier_part_no = text("supplier part number", t.as_deref())?;
    }
    if let Some(t) = &p.description {
        line.description = text("description", t.as_deref())?;
    }
    if let Some(t) = &p.datasheet {
        line.datasheet = web_address(DATASHEET, t.as_deref())?;
    }
    if let Some(t) = &p.link {
        line.link = web_address(LINK, t.as_deref())?;
    }
    if let Some(u) = &p.unit {
        line.unit = Some(<ItemUnit as ecad_model::Word>::parse(u.trim()).ok_or_else(|| CmdError::refused("`unit` is each or m."))?);
    }
    if let Some(q) = &p.qty {
        line.qty = Some(Qty::parse(q.trim()).ok_or_else(|| CmdError::refused("`qty` is a number more than 0, at most 9999."))?);
    }
    if let Some(k) = &p.pack_size {
        line.pack_size = crate::reports::bom::parse_packs(&k.as_ref().map(TextOrNumber::text).unwrap_or_default())?;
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
    if let Some(t) = &p.wire_sizes {
        line.wire_sizes = crate::reports::bom::parse_wire_sizes(t.as_deref().unwrap_or_default())?;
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
