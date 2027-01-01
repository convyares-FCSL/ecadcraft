//! A copy of a whole terminal strip, for `ecadduplicate`: the same terminals, none of them drawn.
//!
//! # Semantics
//! - The copy offers every terminal the strip has, drawn and spare, so all of its own are spare until they are drawn.
//! - A terminal keeps its number or name, its type and all it holds: its fuse rating, level labels, own part and
//!   numbering, marker and new sheet, the accessories after it, its jumper bars and the part lines for it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::TerminalStrip;
use ecad_model::{Device, DeviceId, DeviceType, Document, Op};

use super::edit::Held;
use crate::error::CmdError;
use crate::terminal_strips::items;
use crate::terminal_strips::terminal_blocks as tt;

/// `strip` offering exactly the positions of `held`.
fn offering(doc: &Document, strip: &TerminalStrip, held: &Held) -> TerminalStrip {
    let unknown = strip.offer.iter().filter(|x| tt::by_type_ref(doc, x.terminal_type).is_none());
    let offer = tt::count_entries(&held.counts()).into_iter().chain(unknown.cloned()).collect();
    TerminalStrip { offer, ..strip.clone() }
}

/// Strip `c` as a new one with nothing drawn.
///
/// # Errors
/// A part line that does not read.
pub(crate) fn copy_of(doc: &Document, c: DeviceId, device: &Device, strip: &TerminalStrip) -> Result<Device, CmdError> {
    let held = Held::of(doc, c);
    let mut copy = offering(doc, strip, &held);
    // A block only a jumper bar keeps on the list is no position of the strip.
    let on: BTreeSet<&str> = held.order.iter().map(String::as_str).collect();
    let gone: BTreeSet<String> = strip.blocks().map(|(_, b)| b.label.to_string()).filter(|l| !on.contains(l.as_str())).collect();
    let as_they_are = BTreeMap::new();
    items::relabel(&mut copy, &as_they_are, &gone);
    let keyed = crate::reports::accessories::keyed(doc, Some(&[c]));
    let mut lines = Vec::new();
    crate::reports::bom::moved_for_ops(&keyed, c, &as_they_are, &gone, &mut lines, &mut Vec::new());
    let mut after = match crate::reports::accessories::fold(&keyed, lines)?.into_iter().next() {
        Some(Op::ModifyDevice { after, .. }) => after,
        _ => device.clone(),
    };
    after.device_type = DeviceType::TerminalStrip(copy);
    Ok(after)
}
