//! What closes a strip at its two ends, as three ticks ([`Ends`]), and `stripends`, which sets them.
//!
//! # Semantics
//! - A tick is read off the strip's list of items and is stored nowhere else: it is on while the accessory is there, whoever
//!   placed it (a person, or the strip's rule).
//! - **End stop at the start:** one before the first terminal block. **At the end:** one after the last. **End plate:** one
//!   after the last terminal block, before the end stop. What is put at the end stays there when terminal blocks are added.
//! - Taking a tick off takes every one off that place. An end plate between two terminal blocks is no tick's.

use ecad_model::objects::devices::{GapItem, StripItem, TerminalStrip};
use ecad_model::{DeviceId, IdAllocator};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Whether a strip has each of what closes its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct Ends {
    /// An end stop before the first terminal.
    pub end_stop_start: bool,
    /// An end stop after the last terminal.
    pub end_stop_end: bool,
    /// An end plate after the last terminal.
    pub end_plate: bool,
}

/// One end of the strip.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Start,
    Last,
}

/// Whether item `at` of `strip` is an `item` at `end`.
fn is_there(strip: &TerminalStrip, at: usize, item: &GapItem, end: End) -> bool {
    let block = |i: &StripItem| i.as_block().is_some();
    let past = match end {
        End::Start => !strip.items.iter().take(at).any(block),
        End::Last => !strip.items.iter().skip(at).any(block),
    };
    // On a strip with no terminal block, what closes the strip is at its end and the rest at its start.
    strip.items.get(at).is_some_and(|i| i.as_accessory().is_some_and(|a| a.item == *item && past && (end == End::Last || !a.closes)))
}

fn has(strip: &TerminalStrip, item: &GapItem, end: End) -> bool {
    (0..strip.items.len()).any(|at| is_there(strip, at, item, end))
}

/// `strip` with `item` at `end`, or with none there.
fn set(strip: &mut TerminalStrip, item: GapItem, end: End, on: bool, ids: &mut IdAllocator) {
    if has(strip, &item, end) == on {
        return;
    }
    if !on {
        let kept = (0..strip.items.len()).map(|at| !is_there(strip, at, &item, end)).collect::<Vec<_>>();
        let mut kept = kept.into_iter();
        strip.items.retain(|_| kept.next().unwrap_or(true));
        return;
    }
    let at = match (end, &item) {
        (End::Start, _) => 0,
        (End::Last, GapItem::EndStop) => strip.items.len(),
        (End::Last, _) => strip.items.iter().position(StripItem::closes).unwrap_or(strip.items.len()),
    };
    strip.items.insert(at, StripItem::accessory(ids.fresh(), item, end == End::Last));
}

impl Ends {
    pub fn of(strip: &TerminalStrip) -> Ends {
        Ends {
            end_stop_start: has(strip, &GapItem::EndStop, End::Start),
            end_stop_end: has(strip, &GapItem::EndStop, End::Last),
            end_plate: has(strip, &GapItem::EndPlate, End::Last),
        }
    }
}

/// Puts an end stop at the start or at the end of strips, or an end plate after their last terminal, or takes them off. Only
/// what is given changes. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StripendsParams {
    /// The strips.
    pub strips: Vec<DeviceId>,
    /// An end stop before the first terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_stop_start: Option<bool>,
    /// An end stop after the last terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_stop_end: Option<bool>,
    /// An end plate after the last terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_plate: Option<bool>,
}

/// What a strip has at its ends after `stripends`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EndsOf {
    pub strip: DeviceId,
    pub ends: Ends,
}

/// `stripends`' answer: one entry per strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StripendsReply {
    /// Whether anything changed.
    pub changed: bool,
    pub strips: Vec<EndsOf>,
}
impl Reply for StripendsReply {}

/// `stripends`: the end stops and the end plate of strips.
pub enum Stripends {}
impl Request for Stripends {
    const ID: &'static str = "stripends";
    type Params = StripendsParams;
    type Reply = StripendsReply;
}

impl Generic for Stripends {
    const TITLE: &'static str = "End Stops and End Plate";

    fn run(p: StripendsParams, cx: &mut Cx<'_>) -> Result<Outcome<StripendsReply>, CmdError> {
        if p.strips.is_empty() {
            return Err(CmdError::input("Name the strips with `strips`."));
        }
        let given = [
            (GapItem::EndPlate, End::Last, p.end_plate),
            (GapItem::EndStop, End::Start, p.end_stop_start),
            (GapItem::EndStop, End::Last, p.end_stop_end),
        ];
        let (mut ops, mut strips) = (Vec::new(), Vec::new());
        for c in p.strips.into_iter().collect::<std::collections::BTreeSet<_>>() {
            let tag = || crate::devices::tags::tag_words(cx.doc, c);
            let mut strip = super::strip_of(cx.doc, c).cloned().ok_or_else(|| CmdError::refused(format!("{} is not a terminal strip.", tag())))?;
            for (item, end, on) in &given {
                if let Some(on) = on {
                    set(&mut strip, item.clone(), *end, *on, cx.ids);
                }
            }
            strips.push(EndsOf { strip: c, ends: Ends::of(&strip) });
            ops.extend(super::commands::accessories::strip_op(cx.doc, c, strip));
        }
        Ok(Outcome::edit_if_any("End stops and end plate", ops.clone(), StripendsReply { changed: !ops.is_empty(), strips }))
    }
}
