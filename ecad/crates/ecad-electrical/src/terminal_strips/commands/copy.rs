//! A copy of a whole terminal strip, for `ecadduplicate`: the same terminals, none of them drawn.
//!
//! # Semantics
//! - The copy offers every terminal the strip has, drawn and spare, so all of its own are spare until they are drawn.
//! - Spares are numbered by type ([`crate::terminal_strips::strip_model::spare_positions`]). On a strip whose types are
//!   mixed along the rail, a terminal's number changes; its marker, the accessories after it, its jumper bars and the
//!   part lines for it go with it.
//! - A terminal nobody has drawn has no fuse rating and no level label of its own, so the copy has none.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::TerminalStrip;
use ecad_model::{Device, DeviceId, DeviceType, Document, Op};

use super::edit::{Held, spares};
use crate::error::CmdError;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType};
use crate::terminal_strips::{Offer, items};

/// What a strip's copy is, and how it differs from the strip.
pub(crate) struct StripCopy {
    pub(crate) device: Device,
    /// How many terminals have another number than on the strip.
    pub(crate) renumbered: usize,
    /// Whether the strip has a fuse rating or a level label the copy has not.
    pub(crate) left_out: bool,
}

/// `strip` offering exactly the positions of `held`.
fn offering(strip: &TerminalStrip, held: &Held) -> TerminalStrip {
    let unknown = strip.offer.iter().filter(|x| tt::by_type_ref(x.terminal_type).is_none());
    let offer = tt::count_entries(&held.counts()).into_iter().chain(unknown.cloned()).collect();
    TerminalStrip { offer, ..strip.clone() }
}

/// Each position of `held` that has another number on the copy: the first of a type takes the first spare of that type.
fn renumbering(held: &Held, copy: &TerminalStrip) -> BTreeMap<String, String> {
    let mut free: BTreeMap<usize, std::collections::VecDeque<String>> = BTreeMap::new();
    for (label, ty) in spares(Offer::of_entries(&copy.offer).as_ref(), &[]) {
        free.entry(tt::index_of(ty)).or_default().push_back(label);
    }
    let types: BTreeMap<&str, &'static BlockType> = held.drawn.iter().chain(&held.spare).map(|(l, t)| (l.as_str(), *t)).collect();
    held.order
        .iter()
        .filter_map(|l| Some((l.clone(), free.get_mut(&tt::index_of(types.get(l.as_str())?))?.pop_front()?)))
        .filter(|(was, now)| was != now)
        .collect()
}

/// Strip `c` as a new one with nothing drawn. `keyed` is `doc` with the strip's part lines written out
/// ([`crate::reports::accessories::keyed`]).
///
/// # Errors
/// A part line that does not read.
pub(crate) fn copy_of(doc: &Document, keyed: &Document, c: DeviceId, device: &Device, strip: &TerminalStrip) -> Result<StripCopy, CmdError> {
    let held = Held::of(doc, c);
    let mut copy = offering(strip, &held);
    let map = renumbering(&held, &copy);
    // A block only a jumper bar keeps on the list is no position of the strip.
    let on: BTreeSet<&str> = held.order.iter().map(String::as_str).collect();
    let gone: BTreeSet<String> = strip.blocks().map(|(_, b)| b.label.to_string()).filter(|l| !on.contains(l.as_str())).collect();
    items::relabel(&mut copy, &map, &gone);
    let mut lines = Vec::new();
    crate::reports::bom::moved_for_ops(keyed, c, &map, &gone, &mut lines, &mut Vec::new());
    let mut after = match crate::reports::accessories::fold(doc, keyed, lines)?.into_iter().next() {
        Some(Op::ModifyDevice { after, .. }) => after,
        _ => device.clone(),
    };
    after.device_type = DeviceType::TerminalStrip(copy);
    let left_out = strip.blocks().any(|(_, b)| !b.levels.is_empty() || b.fuse().is_some());
    Ok(StripCopy { device: after, renumbered: map.len(), left_out })
}
