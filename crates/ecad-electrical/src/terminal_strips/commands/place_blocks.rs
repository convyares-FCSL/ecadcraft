//! `terminalblocks` (Place Terminals): one terminal block, or one
//! level, on each wire a fence line crosses. The rules are
//! [`crate::terminal_strips::commands::terminal_strips`]; the command is generic ([`crate::commands::run`]), one
//! definition ([`TerminalBlocks`]), and keeps the last placement for the click tool's defaults. A strip with no
//! function or location takes the page's (or a location box's there), as a placed device does.

use ecad_model::naming::tag;
use ecad_model::objects::wire::WireNumber;
use ecad_model::{ConnectionPointId, DeviceId, Document, Pt, RouteId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

use super::terminal_strips::{TerminalBlocksInput, block_type, connection_points_message, plan_terminal_blocks};
use crate::commands::input::Point;
use crate::commands::input::Said;
use crate::commands::input::{MAX_COORD, OUT_OF_RANGE};
use crate::commands::run::{Cx, Generic, LastPlaced, Outcome, Reply, Request, Slot, State};
use crate::error::CmdError;
use crate::terminal_strips::terminal_blocks::BlockType;

/// One terminal block, or one level, on each wire the line from `from` to `to` crosses (at most 200). A level
/// fills the next position of its type that lacks it. One transaction. A terminal strip is one device with one tag
/// (`-X1`) and many positions: to add terminals to a strip that exists, pass it as `strip` (they take its next
/// positions); never give each terminal a tag of its own.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TerminalBlocksParams {
    /// The strip to join, so its next positions are used (null or absent: a new strip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// PE terminal blocks (without `type`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pe: Option<bool>,
    /// The terminal block type (its offer code, key word or `Feedthrough`).
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none", serialize_with = "type_code")]
    pub ty: Option<Said<&'static BlockType>>,
    /// The level: a level name, a level number, or All.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    /// The position label for the first crossing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    /// One end of the line.
    pub from: Point,
    /// The other end of the line.
    pub to: Point,
}

/// A type written as its type word, which reads back as the same type.
fn type_code<S: Serializer>(ty: &Option<Said<&'static BlockType>>, s: S) -> Result<S::Ok, S::Error> {
    match ty {
        Some(t) => s.serialize_str(&t.0.type_word()),
        None => s.serialize_none(),
    }
}

/// A terminal placed on a crossed wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedBlock {
    /// Its terminal.
    pub connection_point: ConnectionPointId,
    /// Its position.
    pub position: String,
    /// The label shown.
    pub label: String,
    /// The line crossed, now ending on it.
    pub route: RouteId,
    /// The line's other part, from it.
    pub new: RouteId,
}

/// A wire number an out half no longer carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DroppedNumber {
    /// The half's wire.
    pub wire: WireId,
    /// The number it carried before.
    pub number: String,
    /// Whether that number was fixed.
    pub fixed: bool,
}

/// `terminalblocks`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TerminalBlocksReply {
    /// The strip.
    pub strip: DeviceId,
    /// Its tag.
    pub tag: String,
    /// The terminal block type's code.
    #[serde(rename = "type")]
    pub kind: String,
    /// The terminals placed, in crossing order.
    pub connection_points: Vec<PlacedBlock>,
    /// Wires skipped because a terminal of the strip is already there.
    pub skipped: usize,
    /// Wire numbers out halves no longer carry.
    pub dropped_wire_numbers: Vec<DroppedNumber>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for TerminalBlocksReply {}

/// `terminalblocks`: Place Terminals.
pub enum TerminalBlocks {}
impl Request for TerminalBlocks {
    const ID: &'static str = "terminalblocks";
    type Params = TerminalBlocksParams;
    type Reply = TerminalBlocksReply;
}

impl Generic for TerminalBlocks {
    const TITLE: &'static str = "Place Terminals";
    const STATE: State = State::LastPlaced;

    fn run(p: TerminalBlocksParams, cx: &mut Cx<'_>) -> Result<Outcome<TerminalBlocksReply>, CmdError> {
        place(p, None, cx)
    }
}

/// What [`TerminalBlocks`] does; a new strip takes `tag`, or the next one.
///
/// # Errors
/// The command's refusals.
pub fn place(p: TerminalBlocksParams, tag: Option<tag::Entry>, cx: &mut Cx<'_>) -> Result<Outcome<TerminalBlocksReply>, CmdError> {
    let ty = block_type(p.ty.map(|t| t.0), p.pe.unwrap_or(false))?;
    let (from, to) = (p.from.0, p.to.0);
    let bad = |q: Pt| !(q.x.abs() <= MAX_COORD && q.y.abs() <= MAX_COORD);
    if bad(from) || bad(to) {
        return Err(CmdError::refused(OUT_OF_RANGE));
    }
    let page = cx.page.ok_or(CmdError::refused("page view not found"))?;
    let input = TerminalBlocksInput { strip: p.strip, ty, level: p.level, position: p.position, tag, from, to };
    let done = plan_terminal_blocks(cx.ledger, cx.ids, cx.tag_high, page, cx.plain.clone(), input, cx.tolerance)?;
    let f = done.fence;
    // The wire numbers on the crossed lines before: a half that ends up in another net (a fuse
    // position) does not keep its number, which is said.
    let before: Vec<Option<WireNumber>> = f
        .placed
        .iter()
        .map(|(_, _, r, _)| crate::wires::routes::wire_of_route(cx.doc, *r).and_then(|w| cx.doc.wires().get(&w)).and_then(|w| w.number.clone()))
        .collect();
    if let Slot::LastPlaced(last) = &mut cx.state {
        **last = Some(LastPlaced { starter: Some(ty.starter_key(done.level)), device: f.strip });
    }
    // The strip takes the function and location where the line is drawn, as Place proposes them.
    let mid = Pt::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    let spot = crate::symbols::proposals::Spot { device: f.strip, page, at: Some(mid) };
    let propose = [crate::symbols::proposals::Mode::Propose, crate::symbols::proposals::Mode::Propose];
    let mut pending = crate::locations::designations::Pending::default();
    let proposed = crate::symbols::proposals::plan(cx.doc, &f.ops, cx.ids, &[spot], &propose, &[], &mut pending)?;
    let mut ops = f.ops.clone();
    ops.extend(proposed.ops);
    let (label, level) = (done.label, done.level);
    Ok(Outcome::edit_then(label, ops, move |doc| {
        let dropped = dropped_numbers(doc, &f.placed, &before);
        let (shown, message) = connection_points_message(doc, ty, level, &f);
        let message = if dropped.is_empty() {
            message
        } else {
            let list: Vec<&str> = dropped.iter().map(|(_, n)| n.text.as_str()).collect();
            format!(
                "{message} Out halves no longer carry wire number{} {}; they get their own.",
                if list.len() == 1 { "" } else { "s" },
                list.join(", ")
            )
        };
        TerminalBlocksReply {
            strip: f.strip,
            tag: f.tag.clone(),
            kind: ty.type_word(),
            connection_points: f
                .placed
                .iter()
                .zip(&shown)
                .map(|((t, l, r, n), sl)| PlacedBlock { connection_point: *t, position: l.clone(), label: sl.clone(), route: *r, new: *n })
                .collect(),
            skipped: f.skipped,
            dropped_wire_numbers: dropped
                .iter()
                .map(|(w, n)| DroppedNumber { wire: *w, number: n.text.as_str().to_string(), fixed: n.fixed() })
                .collect(),
            message,
        }
    })
    .echo_message())
}

/// The halves of crossed lines that no longer carry the number their line's wire carried before
/// (`before`, by placed connection point): each half's wire and the number it lost.
fn dropped_numbers(
    doc: &Document, placed: &[(ConnectionPointId, String, RouteId, RouteId)], before: &[Option<WireNumber>],
) -> Vec<(WireId, WireNumber)> {
    let mut out = Vec::new();
    for ((_, _, r, n), was) in placed.iter().zip(before) {
        let Some(was) = was else { continue };
        for half in [*r, *n] {
            let Some(w) = crate::wires::routes::wire_of_route(doc, half) else { continue };
            if doc.wires().get(&w).and_then(|x| x.number.as_ref()).map(|x| &x.text) != Some(&was.text) {
                out.push((w, was.clone()));
            }
        }
    }
    out
}
