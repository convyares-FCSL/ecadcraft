//! `plcterminals`: a slot's terminals, set on it or kept for its part. The rules are [`crate::plc::terminals`]; the
//! command is generic ([`crate::commands::run`]), one definition ([`Plcterminals`]).

use ecad_model::objects::slot_terminals::{PlcPart, SlotTerminals};
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::{DeviceId, Document, Op, StyleCatalogue, StyleLayer, StyleRef};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Point, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::plc::channels::first_number;
use crate::plc::node::slot_named;
use crate::plc::terminals::{self, Source, read_rows, rows_text};

/// Sets the terminals of a PLC slot as they are printed on the part: their texts, which channels each serves, the commons
/// and the supply groups. With `slot` alone it answers what they are. The points drawn take the texts in the same step. With
/// `draw` it draws supplies, commons and shields as points on the slot's edge.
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
    /// Draw these on the page, by their printed texts, in a row: supplies, commons and shields not drawn yet. Without any,
    /// every one not drawn yet. Each is one point in the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw: Option<Vec<String>>,
    /// With `draw`: the first one's point (left out: a channel's own beside it, where there is room, and the rest right of the
    /// slot on the page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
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
    /// Its supplies, commons and shields that no page draws yet.
    pub not_drawn: Vec<String>,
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
    let not_drawn = terminals::not_drawn(doc, c).iter().map(|(x, _)| x.name.to_string()).collect();
    PlcterminalsReply { changed, slot: c, from, rows, not_drawn, message }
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

/// `plcterminals {slot, draw, at?}`: draw terminals of slot `c` on the page.
fn draw(p: PlcterminalsParams, c: DeviceId, cx: &mut Cx<'_>) -> Result<Outcome<PlcterminalsReply>, CmdError> {
    use crate::plc::draw::Stand;
    use ecad_model::Pt;
    use ecad_model::geometry::units::Radians;
    let doc = cx.doc;
    let who = crate::devices::tags::tag_words(doc, c);
    let Some(names) = p.draw else { return Err(CmdError::input("`at` goes with `draw`.")) };
    if p.rows.is_some() || p.for_part.is_some() {
        return Err(CmdError::input("`draw` goes without `rows` and `for_part`: set the terminals first."));
    }
    let page = cx.page.ok_or_else(|| CmdError::refused("Open the page to draw them on."))?;
    let which: Vec<_> = if names.is_empty() {
        terminals::next(doc, c)?;
        terminals::not_drawn(doc, c)
    } else {
        for n in &names {
            terminals::undrawn(doc, c, n)?;
        }
        let named = |x: &str| names.iter().any(|n| n.trim() == x);
        terminals::not_drawn(doc, c).into_iter().filter(|(x, _)| named(x.name.as_str())).collect()
    };
    let run = crate::plc::draw::runs_of_slot(doc, c, page).into_iter().max_by(|a, b| a.right.total_cmp(&b.right));
    let pitch = crate::plc::points::POINT_PITCH;
    let (mut at, stand) = match (p.at, run) {
        // Onto the slot's line, when it is near it.
        (Some(q), Some(run)) if (q.0.y - run.top).abs() <= crate::plc::channels::SNAP_TO_LINE => (Pt::new(q.0.x, run.top), run.stand()),
        (Some(q), _) => (q.0, Stand::TOP),
        (None, Some(run)) => (Pt::new(run.next_point(), run.top), run.stand()),
        (None, None) => return Err(CmdError::refused(format!("{who} is not on this page: give `at`, the first terminal's place."))),
    };
    if !at.is_finite() || at.x.abs() > crate::commands::input::MAX_COORD || at.y.abs() > crate::commands::input::MAX_COORD {
        return Err(CmdError::refused(crate::commands::input::OUT_OF_RANGE));
    }
    // Beside their channel, where no place is given.
    let mut places = match p.at {
        None => terminals::places(&which, &terminals::cells_on(doc, c, page), false, terminals::is_free(doc, page)),
        Some(_) => Vec::new(),
    };
    for (_, q, _) in places.iter().filter(|(_, q, _)| (q.y - at.y).abs() < 1.0) {
        at.x = at.x.max(q.x + pitch);
    }
    for (x, _) in &which {
        if !places.iter().any(|(y, ..)| y.name == x.name) {
            places.push((x, at, stand));
            at.x += pitch;
        }
    }
    let mut ops = Vec::new();
    let def = terminals::definition(doc, cx.ids, &mut ops)?;
    let mut points = Vec::new();
    for (x, q, stand) in places {
        points.push((q, terminals::plan(cx.doc, cx.ids, page, &cx.plain, def, c, x, q, (stand, crate::symbols::drawn_scale(doc)), &mut ops)?));
    }
    // A wire that ends at one of them lands on it.
    let here = ecad_model::Placement { origin: Pt::new(0.0, 0.0), rotation: Radians(0.0), mirror: false, scale: 1.0 };
    ops.extend(crate::wires::placing::land_free_ends(doc, page, &here, points).0);
    let drawn: Vec<String> = which.iter().map(|(x, _)| x.name.to_string()).collect();
    let answer = move |doc: &Document| {
        let words = if drawn.len() == 1 { "terminal" } else { "terminals" };
        PlcterminalsReply { message: format!("Drew {who} {words} {}.", drawn.join(", ")), ..reply(doc, c, true) }
    };
    Ok(Outcome::edit_then("Draw PLC terminals", ops, answer).echo_message())
}

impl Generic for Plcterminals {
    const TITLE: &'static str = "PLC Terminals";

    fn run(p: PlcterminalsParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcterminalsReply>, CmdError> {
        let doc = cx.doc;
        let c = slot_named(doc, &p.slot)?;
        let own = crate::plc::edit::slot_of(doc, c).and_then(|m| m.terminals.clone());
        if p.draw.is_some() || p.at.is_some() {
            return draw(p, c, cx);
        }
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
