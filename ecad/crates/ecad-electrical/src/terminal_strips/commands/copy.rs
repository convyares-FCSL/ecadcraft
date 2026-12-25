//! A copy of a whole terminal strip, for `ecadduplicate`: the same terminals, none of them drawn.
//!
//! # Semantics
//! - The copy offers every terminal the strip has, drawn and spare, so all of its own are spare until they are drawn.
//! - A terminal keeps its number and its type. Only one a spare cannot have (a name, or a number past a gap) takes the
//!   first spare of its type, and all it holds goes with it: its fuse rating, level labels, own part and numbering, marker
//!   and new sheet, the accessories after it, its jumper bars and the part lines for it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::TerminalStrip;
use ecad_model::{Device, DeviceId, DeviceType, Document, Op};

use super::edit::{Held, spares_on};
use crate::error::CmdError;
use crate::terminal_strips::terminal_blocks as tt;
use crate::terminal_strips::{Offer, items};

/// What a strip's copy is, and how it differs from the strip.
pub(crate) struct StripCopy {
    pub(crate) device: Device,
    /// How many terminals have another number than on the strip.
    pub(crate) renumbered: usize,
}

/// `strip` offering exactly the positions of `held`.
fn offering(strip: &TerminalStrip, held: &Held) -> TerminalStrip {
    let unknown = strip.offer.iter().filter(|x| tt::by_type_ref(x.terminal_type).is_none());
    let offer = tt::count_entries(&held.counts()).into_iter().chain(unknown.cloned()).collect();
    TerminalStrip { offer, ..strip.clone() }
}

/// Each position of `held` that has another number on the copy: those the copy has no spare of that number and type for,
/// in rail order on the spares of their type that are left.
fn renumbering(held: &Held, copy: &TerminalStrip) -> BTreeMap<String, String> {
    let types: BTreeMap<&str, usize> = held.drawn.iter().chain(&held.spare).map(|(l, t)| (l.as_str(), tt::index_of(t))).collect();
    let mut kept: BTreeSet<String> = BTreeSet::new();
    let mut free: BTreeMap<usize, std::collections::VecDeque<String>> = BTreeMap::new();
    for (label, ty) in spares_on(copy, Offer::of_entries(&copy.offer).as_ref(), &[]) {
        let ty = tt::index_of(ty);
        if types.get(label.as_str()) == Some(&ty) {
            kept.insert(label);
        } else {
            free.entry(ty).or_default().push_back(label);
        }
    }
    let go = held.order.iter().filter(|l| !kept.contains(*l));
    go.filter_map(|l| Some((l.clone(), free.get_mut(types.get(l.as_str())?)?.pop_front()?))).collect()
}

/// Strip `c` as a new one with nothing drawn.
///
/// # Errors
/// A part line that does not read.
pub(crate) fn copy_of(doc: &Document, c: DeviceId, device: &Device, strip: &TerminalStrip) -> Result<StripCopy, CmdError> {
    let held = Held::of(doc, c);
    let mut copy = offering(strip, &held);
    let map = renumbering(&held, &copy);
    // A block only a jumper bar keeps on the list is no position of the strip.
    let on: BTreeSet<&str> = held.order.iter().map(String::as_str).collect();
    let gone: BTreeSet<String> = strip.blocks().map(|(_, b)| b.label.to_string()).filter(|l| !on.contains(l.as_str())).collect();
    items::relabel(&mut copy, &map, &gone);
    let keyed = crate::reports::accessories::keyed(doc, Some(&[c]));
    let mut lines = Vec::new();
    crate::reports::bom::moved_for_ops(&keyed, c, &map, &gone, &mut lines, &mut Vec::new());
    let mut after = match crate::reports::accessories::fold(&keyed, lines)?.into_iter().next() {
        Some(Op::ModifyDevice { after, .. }) => after,
        _ => device.clone(),
    };
    after.device_type = DeviceType::TerminalStrip(copy);
    Ok(StripCopy { device: after, renumbered: map.len() })
}
