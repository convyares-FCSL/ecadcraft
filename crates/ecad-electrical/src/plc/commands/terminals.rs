//! `plcterminals`: a slot's terminals, set on it or kept for its part. The rules are [`crate::plc::terminals`]; the
//! command is generic ([`crate::commands::run`]), one definition ([`Plcterminals`]).

use ecad_model::objects::slot_terminals::{PlcPart, SlotTerminals};
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::{DeviceId, Document, Op, StyleCatalogue, StyleLayer, StyleRef};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::plc::channels::first_number;
use crate::plc::node::slot_named;
use crate::plc::terminals::{self, Source, read_rows, rows_text};

/// Sets the terminals of a PLC slot as they are printed on the part: their texts, which channels each serves, the commons
/// and the supply groups. With `slot` alone it answers what they are. The points drawn take the texts in the same step.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcterminalsParams {
    /// The slot: an ID or a tag.
    pub slot: String,
    /// The terminals, one a line, with a tab or `;` between the columns: the printed text; `signal`, `supply out`, `common`,
    /// `shield` or `supply in` (left out: signal); the channels by the numbers shown (`0`, `0-3`, `1, 5`); the supply
    /// group; the point of the channel's symbol it is drawn at (`U+`; left out: a signal's first). A single column is each
    /// channel's signal terminal in channel order. Null: the slot has none of its own, and shows its part's or counted pins.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rows: Option<Option<String>>,
    /// Keep them for the slot's Manufacturer Part No, for every slot of that part, not on the slot: `rows`, or without it
    /// the slot's own. With `rows` null the project keeps none for the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_part: Option<bool>,
}

/// `plcterminals`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcterminalsReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The slot.
    pub slot: DeviceId,
    /// Where its terminals come from: `counted` from the channel numbers, `slot` or `part`.
    pub from: Source,
    /// They, as `rows` takes them; none when they are counted.
    pub rows: Option<String>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcterminalsReply {}

/// `plcterminals`: a slot's terminals.
pub enum Plcterminals {}
impl Request for Plcterminals {
    const ID: &'static str = "plcterminals";
    type Params = PlcterminalsParams;
    type Reply = PlcterminalsReply;
}

/// What slot `c` has in `doc`, answered.
fn reply(doc: &Document, c: DeviceId, changed: bool) -> PlcterminalsReply {
    let who = crate::devices::tags::tag_words(doc, c);
    let (rows, from) = match terminals::of(doc, c) {
        Some((t, from)) => (Some(rows_text(t, first_number(doc, c))), from),
        None => (None, Source::Counted),
    };
    let message = match from {
        Source::Counted => format!("{who}'s terminals are counted from its channel numbers."),
        Source::Slot => format!("{who}'s terminals are those set on it."),
        Source::Part => format!("{who}'s terminals are its part's."),
    };
    PlcterminalsReply { changed, slot: c, from, rows, message }
}

/// The op that makes `terminals` what the project keeps for the part of slot `c`; `None` when it keeps that already.
fn keep_for_part(cx: &mut Cx<'_>, c: DeviceId, terminals: Option<SlotTerminals>) -> Result<Option<Op>, CmdError> {
    let doc = cx.doc;
    let who = crate::devices::tags::tag_words(doc, c);
    let main = doc.devices().get(&c).and_then(|d| d.main.as_deref());
    let no = main
        .and_then(|m| m.manufacturer_part_no())
        .ok_or_else(|| CmdError::refused(format!("{who} has no Manufacturer Part No to keep them for. Give it one, or set them on the slot.")))?;
    let maker = main.and_then(|m| m.manufacturer.clone());
    // The project's own record of that part; a standard's stays as it is, under it.
    let own = doc.plc_part_record(no, maker.as_ref().map(|m| m.as_str())).filter(|(layer, ..)| *layer == StyleLayer::Project);
    let id = own.map_or_else(|| StyleRef::Own(cx.ids.fresh::<u128>()), |(_, id, _)| id.clone());
    let before = ecad_model::objects::styles::record(doc, StyleLayer::Project, StyleCatalogue::PlcPart, &id).cloned();
    let after = terminals.map(|t| StyleRecord::new(no, StyleBody::PlcPart(PlcPart { manufacturer: maker, terminals: Some(t) })));
    Ok((before != after).then_some(Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::PlcPart, id, before, after }))
}

impl Generic for Plcterminals {
    const TITLE: &'static str = "PLC Terminals";

    fn run(p: PlcterminalsParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcterminalsReply>, CmdError> {
        let doc = cx.doc;
        let c = slot_named(doc, &p.slot)?;
        let own = crate::plc::edit::slot_of(doc, c).and_then(|m| m.terminals.clone());
        let first = first_number(doc, c);
        let given = match &p.rows {
            None => None,
            Some(None) => Some(None),
            Some(Some(t)) if t.trim().is_empty() => Some(None),
            Some(Some(t)) => Some(Some(read_rows(t, first)?)),
        };
        let mut ops = Vec::new();
        let on_slot = if p.for_part == Some(true) {
            let kept = match given {
                Some(t) => t,
                None => Some(own.ok_or_else(|| CmdError::input("Give `rows`: the slot has no terminals of its own to keep for its part."))?),
            };
            ops.extend(keep_for_part(cx, c, kept)?);
            None
        } else {
            match given {
                Some(t) => t,
                None => return Ok(Outcome::answer(reply(doc, c, false)).echo_message()),
            }
        };
        crate::plc::edit::slot(doc, &mut ops, c, |m| m.terminals = on_slot);
        if ops.is_empty() {
            return Ok(Outcome::answer(reply(doc, c, false)).echo_message());
        }
        Ok(Outcome::edit_then("PLC terminals", ops, move |doc: &Document| reply(doc, c, true)).echo_message())
    }
}
