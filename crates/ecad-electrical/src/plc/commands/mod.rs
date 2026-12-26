//! The rules of the PLC commands: a slot's place in its node (`plcslot`), its type
//! (`plctype`), its channels on the page (`plcchannels`, `plcchannel`), its page (`plcpage`),
//! the addresses (`plcaddress`) and the tags (`plcmakevariables`). Each function reads the document and
//! returns the ops to commit and what to report. The generic commands built on them are declared in
//! this folder's modules (`plcslot`, `plcnodes`, `plctype` in [`nodes`]; `plcaddress`,
//! `plcchannel`, `iolist`, `plcimport` and `plcexport`, `plcmakevariables` in the slot of their name;
//! the runner reads the parameters and the files, commits and answers). `plcchannels` and `plcpage`
//! place drawing and stay session commands in the engine.
//!
//! Excludes: the tag file formats ([`crate::plc::exchange`]).

pub mod address;
pub mod channel;
pub mod exchange;
pub mod iolist;
pub mod nodes;
pub mod terminals;
pub mod variables;

use ecad_model::geometry::units::{Degrees, Radians};
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::book::Book;
use ecad_model::objects::plc::{IoStart, PlcType, Signal};
use ecad_model::{
    ChannelRole, ConnectionPoint, ConnectionPointId, DeviceId, Document, IdAllocator, Ledger, Op, PageId, Placement, Pt, Style, Subject, Word,
};

use crate::defaults;
use crate::devices::tags::TagHigh;
use crate::error::CmdError;
use crate::plc::address::{MAX_BYTE, MAX_SIZE, snapshot};
use crate::plc::channels::{
    Join, MAX_FENCE, MAX_INDEX, MAX_PIN, ch_value, channels_words, first_number, land_cell, landings, new_slot_ops, numbered_for, pins_for,
    plan_cell, point_of, points, renumber, role_at, role_named, roles_of, spacing_refusal,
};
use crate::plc::node::{self, MAX_CHANNELS, NodeRef, SlotKind, SlotType, channel_count, has_channels, node_named, slot_named, with_article};
use crate::plc::points::{Wiring, wiring_of};
use crate::plc::signals;
use crate::plc::slot_kind_of;
use crate::plc::{draw, terminals as edge};

// ---------------------------------------------------------------- slots and slot types

/// The node `plcslot` puts a slot in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeChoice<'a> {
    /// Its own node, else the only one.
    Default,
    /// No node: take the slot out.
    Out,
    /// The node named (an ID or a tag).
    Named(&'a str),
}

/// The slot number `plcslot` names, read (a whole number 0–999), checked against taking the slot out.
///
/// # Errors
/// A slot that does not read, or a slot with `node: null`.
pub(crate) fn slot_number_given(out: bool, slot_number: Option<&str>) -> Result<Option<u32>, CmdError> {
    let slot_number = slot_number.map(node::read_slot_number).transpose()?;
    if out && slot_number.is_some() {
        return Err(CmdError::input("`slot_number` is the number of a slot in a node; `node: null` takes the slot out of its node."));
    }
    Ok(slot_number)
}

/// `plcslot`: the slot named `slot` and the ops that put it in `slot_number` of `node`
/// (swapping with the slot there when `swap`), or take it out of its node.
///
/// # Errors
/// No such slot or node, and the refusals of [`node::plan_slot`].
pub(crate) fn slot_plan(
    doc: &Document, slot: &str, node: NodeChoice<'_>, slot_number: Option<u32>, swap: bool,
) -> Result<(DeviceId, Vec<Op>), CmdError> {
    let slot = slot_named(doc, slot)?;
    let ops = match node {
        NodeChoice::Out => node::slot_ops(doc, slot, None),
        NodeChoice::Default => node::plan_slot(doc, slot, None, slot_number, swap)?,
        NodeChoice::Named(t) => {
            let r = node_named(doc, t)?;
            node::plan_slot(doc, slot, Some(r), slot_number, swap)?
        }
    };
    Ok((slot, ops))
}

/// What `plctype` does.
#[derive(Debug, Clone)]
pub(crate) struct PlcTypePlan {
    pub slot: DeviceId,
    /// The ops; empty when the slot is that type already.
    pub ops: Vec<Op>,
    pub message: String,
}

/// `plctype {slot, plc_type}`: change what a slot is. Its body symbols show the new type's
/// body; the component's own symbol follows; a description that was the old body's name becomes
/// the new one's; safe states the new type cannot hold are cleared. Channel cells already drawn keep
/// their own symbols (a `channel-type` Check says so).
///
/// A slot keeps its channels: each as it is where the new type has channels of any kind, else as many, all with the new
/// type's signal. One drawn nowhere yet changes from any type to any; nothing of it is on a page to follow.
///
/// # Errors
/// No such slot, a type whose body has other terminals (once drawn), no slot body drawn, or a signal (a channel in use,
/// named or drawn) at or past the new type's channel count.
pub(crate) fn plan_plc_type(doc: &Document, ids: &mut IdAllocator, slot: &str, stated: &PlcType) -> Result<PlcTypePlan, CmdError> {
    let c = slot_named(doc, slot)?;
    let who = crate::devices::tags::tag_words(doc, c);
    let from = slot_kind_of(doc, c).ok_or_else(|| CmdError::refused(format!("{who} is not a PLC slot.")))?;
    let to = SlotKind::of_stated(stated);
    let old = crate::plc::edit::slot_of(doc, c).ok_or_else(|| CmdError::refused(format!("{who} is not a PLC slot.")))?;
    let is = match to {
        SlotKind::Drive | SlotKind::Custom => node::stated_name(stated),
        _ => with_article(to),
    };
    if SlotType(old.plc_type.clone()).text() == SlotType(stated.clone()).text() {
        return Ok(PlcTypePlan { slot: c, ops: Vec::new(), message: format!("{who} is {is} already.") });
    }
    let undrawn = doc.representations_of(Subject::Device(c)).next().is_none();
    if !undrawn && !from.is_on_io_body() {
        return Err(CmdError::refused(format!(
            "{who} is a {}, and its symbol has other terminals: its type can be changed once it is off the page.",
            from.noun()
        )));
    }
    if !undrawn && !to.is_on_io_body() {
        return Err(CmdError::refused(format!(
            "{who} is drawn, and {is} has other terminals. Delete its symbols first, or change it to an I/O type."
        )));
    }
    // No signal may be left on a channel the new type does not have:
    // a channel in use, named or drawn at or past the new count refuses it.
    // The new type, with the project's channel count for it, or the channels the slot has.
    let mut new_type = crate::plc::types::new_type(doc, &crate::plc::types::of_stated(stated.clone()));
    let count = channel_count(doc, c);
    let keeps_each = to.keeps_channels() && !old.groups.is_empty();
    let ecad_model::DeviceType::PlcSlot(new_slot) = &mut new_type else { return Err(CmdError::refused("That type is not a slot's.")) };
    if keeps_each {
        new_slot.groups = old.groups.clone();
    } else if !old.groups.is_empty() {
        new_slot.set_channel_count(u16::try_from(count).unwrap_or(ecad_model::objects::plc::MAX_CHANNELS));
    }
    if let (PlcType::Drive(new), PlcType::Drive(old)) = (&mut new_slot.plc_type, &old.plc_type) {
        new.axes = old.axes;
    }
    let room = new_slot.channel_count();
    let chans = crate::plc::channel_data(doc, c);
    let in_use = |ch: &crate::plc::ChannelData| !ch.state().is_free() || !ch.points.is_empty();
    let signals_n = chans.values().filter(|ch| in_use(ch)).count();
    let outside = chans.iter().filter(|(i, ch)| **i >= room && in_use(ch)).count();
    if outside > 0 && !keeps_each {
        let n = |k: usize, one: &str, many: &str| if k == 1 { format!("1 {one}") } else { format!("{k} {many}") };
        return Err(CmdError::refused(format!(
            "{who} has {}; {is} has {}. Move or remove {} first.",
            n(signals_n, "signal", "signals"),
            n(usize::try_from(room).unwrap_or(usize::MAX), "channel", "channels"),
            n(outside, "signal", "signals")
        )));
    }
    let new_starter = to.drawn_as().map(crate::symbols::catalogue::starter).ok_or(CmdError::refused("No slot body for that type."))?;
    let mut ops = Vec::new();
    let def = match crate::symbols::catalogue::embedded(doc, new_starter) {
        Some(d) => d,
        None => {
            let d: ecad_model::DefinitionId = ids.fresh();
            ops.push(Op::EmbedDefinition { id: d, definition: new_starter.definition()?.clone() });
            d
        }
    };
    let mut bodies = 0;
    let mut old_defs = BTreeSet::new();
    for (_, r) in doc.representations_of(Subject::Device(c)) {
        let Some(st) = crate::devices::tags::rep_starter(doc, r) else { continue };
        if SlotKind::of_symbol(st).is_none() {
            continue;
        }
        for item in &r.items {
            let Some(before) = doc.items().get(item).cloned() else { continue };
            let ecad_model::ItemKind::Symbol(sym) = &before.kind else { continue };
            old_defs.insert(sym.definition);
            bodies += 1;
            if sym.definition == def {
                continue;
            }
            let after = ecad_model::Item {
                kind: ecad_model::ItemKind::Symbol(ecad_model::SymbolInstance { definition: def, placement: sym.placement }),
                ..before.clone()
            };
            ops.push(Op::ModifyItem { id: *item, before, after });
        }
    }
    let comp = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    if undrawn && let Some(d) = comp.definition {
        let own = doc.definitions().get(&d).and_then(crate::symbols::catalogue::of_definition);
        if own.is_none_or(|s| SlotKind::of_symbol(s).is_none()) {
            return Err(CmdError::refused(format!(
                "{who} is made from its own library symbol, which says what it is. Add a slot of the type you need."
            )));
        }
        old_defs.insert(d);
    }
    if bodies == 0 && !undrawn {
        return Err(CmdError::refused(format!(
            "{who} has no slot body drawn; its type comes from its channel symbols. Place a {} body for it.",
            to.noun()
        )));
    }
    if let Some(d) = comp.definition.filter(|d| *d != def && old_defs.contains(d)) {
        ops.push(Op::SetDeviceDefinition { id: c, before: Some(d), after: Some(def) });
    }
    // The slot's node, slot, attributes, pinned block and its channels' data stay; what they carry follows the
    // type, and a safe state or a range they cannot hold then goes.
    let mut probe = new_slot.clone();
    if !keeps_each {
        for (i, ch) in old.channels() {
            let kind = probe.signal_of(i).map(Signal::kind);
            let mut ch = ecad_model::objects::plc::Channel { signal: None, ..ch.clone() };
            signals::drop_what_does_not_fit(&mut ch, kind);
            probe.edit_channel(i, |x| *x = ch);
        }
    }
    crate::plc::edit::slot(doc, &mut ops, c, |m| {
        m.plc_type = probe.plc_type;
        m.groups = probe.groups;
    });
    let message = format!("{who} is now {is}. {}", node::change_words(from, to, has_channels(doc, c).then_some(count)));
    Ok(PlcTypePlan { slot: c, ops, message })
}

/// Refuses slot `c` a count of `n` channels when a channel it would lose is wired, or has a description, a PLC
/// variable, a typed address or a range.
///
/// # Errors
/// The channels that would lose something, by their numbers.
pub(crate) fn keeps_channels(doc: &Document, c: DeviceId, n: u32) -> Result<(), CmdError> {
    const SAID: usize = 6;
    let had = channel_count(doc, c);
    let first = first_number(doc, c);
    let lost: Vec<String> = crate::plc::channel_data(doc, c)
        .iter()
        .filter(|(i, _)| (n..had).contains(*i))
        .filter_map(|(i, ch)| {
            let holds = [
                (ch.used, "wired"),
                (ch.text.is_some(), "description"),
                (ch.plc_variable.is_some(), "PLC variable"),
                (ch.typed.is_some(), "typed address"),
                (ch.range.is_some(), "range"),
            ];
            let holds: Vec<&str> = holds.iter().filter(|(has, _)| *has).map(|(_, w)| *w).collect();
            (!holds.is_empty()).then(|| format!("{} ({})", i.saturating_add(first), holds.join(", ")))
        })
        .collect();
    if lost.is_empty() {
        return Ok(());
    }
    let one = lost.len() == 1;
    let more = lost.len().saturating_sub(SAID);
    let list = lost.iter().take(SAID).cloned().collect::<Vec<_>>().join(", ");
    Err(CmdError::refused(format!(
        "{} cannot go from {had} to {n} channels: {} {list}{} would be lost. Move or clear {} first.",
        crate::devices::tags::tag_words(doc, c),
        if one { "channel" } else { "channels" },
        if more > 0 { format!(" and {more} more") } else { String::new() },
        if one { "it" } else { "them" },
    )))
}

// ---------------------------------------------------------------- tags

/// The slots `plcmakevariables` fills: slot `slot`, or every slot of node `node`, and their words.
///
/// # Errors
/// Neither or both, or no such slot or node.
pub(crate) fn variable_slots(doc: &Document, slot: Option<&str>, node: Option<&str>) -> Result<(Vec<DeviceId>, String), CmdError> {
    match (slot, node) {
        (Some(c), None) => {
            let c = slot_named(doc, c)?;
            Ok((vec![c], crate::devices::tags::tag_words(doc, c)))
        }
        (None, Some(r)) => {
            let r = node_named(doc, r)?;
            let slots: Vec<DeviceId> = node::slots_naming(doc, r).into_iter().map(|(c, _)| c).collect();
            Ok((slots, format!("node {}", crate::devices::tags::tag_words(doc, r))))
        }
        _ => Err(CmdError::input("Give `slot` or `node` (an ID or tag).")),
    }
}

// ---------------------------------------------------------------- addresses

/// What `plcaddress` is given. Each value: absent (`None`), null (`Some(None)`, unpins or goes
/// back to the default) or the text written.
#[derive(Debug, Clone, Default)]
pub(crate) struct AddressInput {
    pub node: Option<String>,
    pub slot: Option<String>,
    pub style: Option<Option<crate::plc::address::Style>>,
    pub input_start: Option<Option<String>>,
    pub output_start: Option<Option<String>>,
    pub size: Option<Option<String>>,
    pub fix: bool,
    pub clear: bool,
    /// Clear the addresses typed by hand too.
    pub clear_typed: bool,
}

/// What `plcaddress` changes.
#[derive(Debug, Clone)]
pub(crate) struct AddressPlan {
    /// The node's or slot's tag.
    pub who: String,
    /// The node whose slots' addresses may move.
    pub node: Option<DeviceId>,
    /// The slot, when it is one slot's.
    pub slot: Option<DeviceId>,
    /// What `fix` or `clear` did, in words (empty without them).
    pub tail: String,
    pub ops: Vec<Op>,
}

/// Take every address typed by hand off slot `c`'s channels, so that they follow the automatic ones.
fn clear_typed(doc: &Document, ops: &mut Vec<Op>, c: DeviceId) {
    let typed: Vec<u32> = crate::plc::edit::slot_of(doc, c)
        .map(|m| m.channels().into_iter().filter(|(_, ch)| ch.address.is_some()).map(|(i, _)| i).collect())
        .unwrap_or_default();
    if !typed.is_empty() {
        crate::plc::edit::slot(doc, ops, c, |m| {
            for i in typed {
                m.edit_channel(i, |ch| ch.address = None);
            }
        });
    }
}

/// `plcaddress {node | slot, …}`: a node's address style and starts (and
/// pinning or unpinning every slot), or where a slot's inputs and outputs are pinned, and their size.
///
/// # Errors
/// No such node or slot, a value that is not one of its setting's, `fix` with `clear`, or a start
/// or size out of range.
pub(crate) fn plan_address(doc: &Document, input: &AddressInput) -> Result<AddressPlan, CmdError> {
    let mut ops = Vec::new();
    let word = |v: &Option<String>| v.as_deref().map(|s| s.trim().to_string());
    if let Some(rv) = &input.node {
        let r = node_named(doc, rv)?;
        let before = snapshot(doc, r);
        if let Some(v) = input.style {
            // The node's own style; none follows the project's.
            let style = v.map(crate::plc::address::Style::stored);
            crate::plc::edit::node(doc, &mut ops, r, |s| s.address_style = style);
        }
        for (key, value, input_side) in [("input_start", &input.input_start, true), ("output_start", &input.output_start, false)] {
            let Some(v) = value else { continue };
            let n = match word(v).filter(|x| !x.is_empty()) {
                None => None,
                Some(x) => Some(ecad_model::naming::words::uint(&x, crate::plc::address::MAX_BYTE).filter(|_| x.len() <= 5).ok_or_else(|| {
                    CmdError::refused(format!("`{key}` {x} is not a whole number of bytes from 0 to {}.", crate::plc::address::MAX_BYTE))
                })?),
            };
            crate::plc::edit::node(doc, &mut ops, r, |s| if input_side { s.start.input = n } else { s.start.output = n });
        }
        if input.fix && input.clear {
            return Err(CmdError::input("`fix` pins every slot; `clear` unpins them: give one."));
        }
        let mut pinned_n = 0;
        if input.fix || input.clear {
            for (c, b) in before.iter().filter(|(c, _)| node::node_ref(doc, **c) == NodeRef::Node(r)) {
                let now = IoStart { input: b.input.map(|x| x.0), output: b.output.map(|x| x.0) };
                let after = if input.fix { now } else { IoStart::default() };
                if crate::plc::address::pinned(doc, *c) != after {
                    crate::plc::edit::slot(doc, &mut ops, *c, |m| m.address.start = after);
                    pinned_n += 1;
                }
            }
        }
        if input.clear_typed {
            for (c, _) in node::slots_naming(doc, r) {
                clear_typed(doc, &mut ops, c);
            }
        }
        let tail = if input.fix {
            format!("{pinned_n} slot{} pinned at their current addresses", if pinned_n == 1 { "" } else { "s" })
        } else if input.clear {
            format!("{pinned_n} slot{} unpinned", if pinned_n == 1 { "" } else { "s" })
        } else {
            String::new()
        };
        return Ok(AddressPlan { who: crate::devices::tags::tag_words(doc, r), node: Some(r), slot: None, tail, ops });
    }
    let c = slot_named(doc, input.slot.as_deref().ok_or(CmdError::input("`slot` (a slot's ID or tag) is required"))?)?;
    if let Some(v) = input.style {
        // The slot's own style, over its node's; none follows the node's.
        let style = v.map(crate::plc::address::Style::stored);
        crate::plc::edit::slot(doc, &mut ops, c, |m| m.address_style = style);
    }
    for (key, value, max) in
        [("input_start", &input.input_start, MAX_BYTE), ("output_start", &input.output_start, MAX_BYTE), ("size", &input.size, MAX_SIZE)]
    {
        let Some(v) = value else { continue };
        let value = word(v).filter(|x| !x.is_empty());
        let n = match &value {
            None => None,
            Some(x) => Some(
                // A start reads as the person types it (`%Q4.0`, `Q4`, `4`): one grammar, in `input`.
                if key == "size" {
                    ecad_model::naming::words::uint(x, max).filter(|n| x.len() <= 5 && *n >= 1)
                } else {
                    crate::fields::plc_start(x).ok().flatten().filter(|n| *n <= max)
                }
                .ok_or_else(|| CmdError::refused(format!("`{key}` is a whole number of bytes from {} to {max}.", u32::from(key == "size"))))?,
            ),
        };
        crate::plc::edit::slot(doc, &mut ops, c, |m| match key {
            "input_start" => m.address.start.input = n,
            "output_start" => m.address.start.output = n,
            _ => m.address.size = n,
        });
    }
    if input.clear_typed {
        clear_typed(doc, &mut ops, c);
    }
    let r = match node::node_ref(doc, c) {
        NodeRef::Node(r) => Some(r),
        _ => None,
    };
    Ok(AddressPlan { who: crate::devices::tags::tag_words(doc, c), node: r, slot: Some(c), tail: String::new(), ops })
}

// ---------------------------------------------------------------- channels

/// A channel number written as text (a number as shown, or a 0-based index): 0 to [`MAX_INDEX`].
///
/// # Errors
/// Anything else, in words.
pub fn channel_number(text: &str) -> Result<u32, CmdError> {
    text.trim()
        .parse::<u64>()
        .ok()
        .filter(|n| *n <= u64::from(MAX_INDEX))
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| CmdError::refused(format!("A channel is a whole number from 0 to {MAX_INDEX}.")))
}

/// The slot `slot` names (an ID or a tag), which must be a slot with channels, and its type.
///
/// # Errors
/// No such slot, or a slot without channels.
pub fn channel_slot(doc: &Document, slot: &str) -> Result<(DeviceId, SlotKind), CmdError> {
    let c = slot_named(doc, slot)?;
    let t = slot_kind_of(doc, c).ok_or(CmdError::refused("Not a PLC slot."))?;
    if !has_channels(doc, c) {
        return Err(CmdError::refused(format!("{} is a {}; it has no channels.", crate::devices::tags::tag_words(doc, c), t.noun())));
    }
    Ok((c, t))
}

/// What the fence form of `plcchannels` is given (besides its slot).
#[derive(Debug, Clone)]
pub struct FenceInput {
    /// A new slot's type; absent: DI.
    pub ty: Option<SlotKind>,
    /// What a new slot's channels carry; absent: its type's first signal.
    pub signal: Option<String>,
    /// The first channel number, as shown.
    pub first: Option<u32>,
    /// The point role landed on each wire.
    pub point: Option<String>,
    pub from: Pt,
    pub to: Pt,
}

/// A planned Place Channels line or rest.
#[derive(Debug, Clone)]
pub struct ChannelsPlan {
    pub ops: Vec<Op>,
    pub slot: DeviceId,
    pub tag: String,
    pub ty: SlotKind,
    /// The starter key of the cells (the next place's default).
    pub starter: crate::symbols::StarterKey,
    /// The channel indexes drawn, in order.
    pub placed: Vec<u32>,
    /// The slot's first channel number.
    pub first: u32,
    /// The pins drawn.
    pub pins: Vec<String>,
    /// How many wires the cells landed on (one per point landed).
    pub wires: usize,
    /// The slot's other pins were renumbered for its new last channel.
    pub renumbered: bool,
}

/// `plcchannels {slot?, plc_type?, first?, point?, from, to}`: one channel cell on
/// each wire the line crosses, in order, of slot `slot` (or a new slot of type `ty`). One line draws channels wired
/// alike: as the first of them.
///
/// # Errors
/// An unknown type or point, no wire or too many crossed, cells too close, no channel left, or a
/// refusal of one landing.
#[allow(clippy::too_many_arguments)]
pub fn plan_channels(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, slot: Option<(DeviceId, SlotKind)>, input: &FenceInput,
    tol: f64,
) -> Result<ChannelsPlan, CmdError> {
    let doc = ledger.document();
    let t = match (slot, &input.ty) {
        (Some((_, t)), _) => t,
        (None, Some(t)) => *t,
        (None, None) => SlotKind::Di,
    };
    let found = crate::cables::slash::crossings(doc, page, input.from, input.to, tol);
    if found.members.len() > MAX_FENCE {
        return Err(CmdError::refused(format!("That line crosses {} wires; at most {MAX_FENCE} at once. Draw a shorter line.", found.members.len())));
    }
    if found.members.is_empty() {
        return Err(CmdError::refused("The line crosses no wire. Draw it across the wires to land."));
    }
    // The cell of the channel the line starts at; it takes the channels wired as that one.
    const NO_CELL: &str = "No channel symbol draws that signal.";
    let wiring = match slot {
        Some((c, _)) => {
            let drawn = points(doc, c);
            let at = input.first.map(|x| x.saturating_sub(first_number(doc, c)));
            wiring_of(doc, c, at.or_else(|| (0..channel_count(doc, c)).find(|i| !drawn.contains_key(i))).unwrap_or(0))
        }
        None => match (&input.signal, t.first_signal()) {
            (Some(s), Some(of)) => Wiring::of(&signals::signal_named(of.kind(), s)?),
            (_, of) => of.as_ref().and_then(Wiring::of),
        },
    }
    .ok_or(CmdError::refused(NO_CELL))?;
    let starter = crate::symbols::catalogue::starter(wiring.cell());
    let point_role = match &input.point {
        Some(w) => Some(role_named(starter, w)?),
        None => None,
    };
    // A wire where a channel's own supply or shield stands lands on that, not on a channel.
    let own = slot.map_or(0, |(c, _)| {
        let from = input.first.map(|x| x.saturating_sub(first_number(doc, c)));
        let drawn = points(doc, c);
        edge::beside_channel(doc, c, from.or_else(|| (0..channel_count(doc, c)).find(|i| !drawn.contains_key(i))).unwrap_or(0))
    });
    let (members, beside) = if wiring.points().len() == 1 { split_beside(&found.members, own) } else { (found.members.clone(), Vec::new()) };
    let landings = landings(doc, starter, &members, point_role);
    // Cells are one width apart at least, or they overlap.
    let anchors: Vec<crate::cables::slash::Crossing> = landings.iter().filter_map(|l| l.points.first().map(|x| x.1)).collect();
    if let Some(e) = spacing_refusal(doc, starter, wiring, &anchors) {
        return Err(CmdError::refused(e));
    }
    let mut ops = Vec::new();
    let def = crate::terminal_strips::commands::terminal_strips::definition_for(doc, ids, starter, &mut ops)?;
    let (slot, tag, new) = match slot {
        Some((c, _)) => (c, crate::devices::tags::tag_words(doc, c), false),
        None => {
            let (c, tag) = new_slot_ops(ledger, ids, high, starter, def, None, &mut ops)?;
            crate::plc::types::shape_new_slot(doc, &mut ops, c, crate::plc::types::NewSlot { signal: input.signal.clone(), ..Default::default() })?;
            (c, tag, true)
        }
    };
    let first = first_number(doc, slot);
    let roles = roles_of(starter);
    let pts = if new { BTreeMap::new() } else { points(doc, slot) };
    let mut next = match input.first {
        Some(x) => x.checked_sub(first).ok_or_else(|| CmdError::refused(format!("{tag}'s channels start at {first}.")))?,
        None => (0..MAX_INDEX).find(|i| !pts.contains_key(i)).unwrap_or(0),
    };
    let mut placed: Vec<u32> = Vec::new();
    for _ in &landings {
        while (pts.contains_key(&next) || !(new || wiring_of(doc, slot, next) == Some(wiring))) && next < MAX_INDEX {
            next += 1;
        }
        if !new && next >= channel_count(doc, slot).max(MAX_CHANNELS) {
            return Err(CmdError::refused(format!("{tag} has no channel left to draw.")));
        }
        placed.push(next);
        next += 1;
    }
    // The pins are numbered once, for the slot as it ends.
    let last = placed.last().copied();
    let (n, moved, mut used) = if new {
        // The new slot is made in `ops`: its count is the one it is made with.
        let made = crate::plc::edit::current(doc, &ops, slot).and_then(|d| match d.device_type {
            ecad_model::DeviceType::PlcSlot(m) => Some(m.channel_count()),
            _ => None,
        });
        (made.unwrap_or(0).max(last.map_or(0, |i| i.saturating_add(1))), Vec::new(), BTreeSet::new())
    } else {
        let n = numbered_for(doc, slot, last);
        let (moved, used) = renumber(doc, slot, numbered_for(doc, slot, None), n)?;
        (n, moved, used)
    };
    let renumbered = !moved.is_empty();
    ops.extend(moved);
    let mut all_pins: Vec<String> = Vec::new();
    let def_terms = &starter.definition()?.connection_points;
    const NO_ROLE: &str = "The channel symbol has no point for that role.";
    const NO_POINT: &str = "The channel symbol has no point.";
    // The routes the cells change, planned together: a wire teed onto two crossed leads changes once.
    let mut edits = crate::wires::routes::RouteEdits::new(doc);
    let mut cells = Vec::new();
    for (l, index) in landings.iter().zip(placed.iter().copied()) {
        let pins = pins_for(doc, (!new).then_some(slot), n, index, &roles, &mut used);
        let j = Join { index, pins: roles.iter().copied().zip(pins.clone()).collect(), renumbered: Vec::new() };
        // The cell's first landing point sits on its crossing, the cell turned as its wire runs.
        let (role0, m0) = l.points.first().copied().ok_or(CmdError::refused(NO_POINT))?;
        let local = role_at(def_terms, role0).ok_or(CmdError::refused(NO_ROLE))?;
        let turn = Placement { origin: Pt::new(0.0, 0.0), rotation: l.rotation, mirror: false, scale: 1.0 }.apply(local);
        let pl = Placement { origin: Pt::new(m0.at.x - turn.x, m0.at.y - turn.y), rotation: l.rotation, mirror: false, scale: 1.0 };
        let cell = plan_cell(ids, page, style.clone(), def, starter, slot, &j, pl, &mut ops)?;
        cells.extend(edge::Drawn::of(index, starter, &pl));
        for (role, m) in &l.points {
            let at = role_at(def_terms, *role).map(|q| pl.apply(q)).ok_or(CmdError::refused(NO_ROLE))?;
            let on = crate::wires::placing::on_route_of(doc, m.route, at).ok_or(CmdError::refused("A crossed wire has no route here."))?;
            let tid = cell.connection_points.iter().find(|x| x.0 == *role).map(|x| x.1).ok_or(CmdError::refused(NO_POINT))?;
            let land = land_cell(doc, ids, on, tid, &mut edits)
                .map_err(|e| CmdError::refused(format!("{e} ({})", crate::cables::slash::position_name(doc, m.position))))?;
            ops.extend(land);
        }
        all_pins.extend(pins);
    }
    let on_wire = |q: Pt| beside.iter().find(|m| (m.at.x - q.x).abs() <= BESIDE_TOL);
    let is_free = edge::is_free(doc, page);
    let free = |q: Pt| on_wire(q).is_some() || is_free(q);
    let made = edge::place_with(doc, ids, page, &style, slot, &cells, true, free, &mut ops)?;
    let mut wires: usize = landings.iter().map(|l| l.points.len()).sum();
    for (t, q) in made {
        if let Some(on) = on_wire(q).and_then(|m| crate::wires::placing::on_route_of(doc, m.route, q)) {
            ops.extend(land_cell(doc, ids, on, t, &mut edits)?);
            wires += 1;
        }
    }
    ops.extend(edits.ops());
    Ok(ChannelsPlan { ops, slot, tag, ty: t, starter: starter.key, placed, first, pins: all_pins, wires, renumbered })
}

/// How far a wire may be from where a terminal stands and still land on it, mm.
const BESIDE_TOL: f64 = 0.5;

/// `members` as those that land on a channel and those that land on one of the `own` terminals after it: a wire a whole
/// number of points right of the last channel's, up to `own` of them.
fn split_beside(
    members: &[crate::cables::slash::Crossing], own: usize,
) -> (Vec<crate::cables::slash::Crossing>, Vec<crate::cables::slash::Crossing>) {
    if own == 0 {
        return (members.to_vec(), Vec::new());
    }
    let mut across: Vec<(usize, f64)> = members.iter().map(|m| m.at.x).enumerate().collect();
    across.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut beside = BTreeSet::new();
    let mut channel: Option<f64> = None;
    for (i, x) in across {
        let is_own = |from: f64| {
            let steps = ((x - from) / crate::plc::points::POINT_PITCH).round();
            steps >= 1.0 && steps <= own as f64 && (x - from - steps * crate::plc::points::POINT_PITCH).abs() <= BESIDE_TOL
        };
        if channel.is_some_and(is_own) {
            beside.insert(i);
        } else {
            channel = Some(x);
        }
    }
    let of = |own: bool| members.iter().enumerate().filter(|(i, _)| beside.contains(i) == own).map(|(_, m)| *m).collect();
    (of(false), of(true))
}

/// The cells that draw channels of a slot, each its own: a channel whose signal no cell draws has none.
struct Cells(Vec<(u32, &'static crate::symbols::Starter)>);

impl Cells {
    fn of(doc: &Document, c: DeviceId, channels: &[u32]) -> Cells {
        let cell = |i: &u32| wiring_of(doc, c, *i).map(|w| (*i, crate::symbols::catalogue::starter(w.cell())));
        Cells(channels.iter().filter_map(cell).collect())
    }

    fn first(&self) -> Option<&'static crate::symbols::Starter> {
        self.0.first().map(|(_, s)| *s)
    }

    fn widest(&self) -> f64 {
        self.0.iter().map(|(_, s)| s.size().0).fold(0.0, f64::max)
    }

    /// The definition of each cell, embedded by `ops` where the project has it not yet.
    fn definitions(
        &self, doc: &Document, ids: &mut IdAllocator, ops: &mut Vec<Op>,
    ) -> Result<BTreeMap<crate::symbols::StarterKey, ecad_model::DefinitionId>, CmdError> {
        let mut out = BTreeMap::new();
        for (_, s) in &self.0 {
            if let std::collections::btree_map::Entry::Vacant(e) = out.entry(s.key) {
                e.insert(crate::terminal_strips::commands::terminal_strips::definition_for(doc, ids, s, ops)?);
            }
        }
        Ok(out)
    }
}

/// Where `plcchannels rest` draws: the first cell's place and the distance between cells.
#[derive(Debug, Clone, Copy, Default)]
pub struct RestAt {
    /// The first cell's place (absent: right of the slot's last cell on the page).
    pub at: Option<Pt>,
    /// From one cell's centre to the next, mm (absent: as the slot's last two cells on that line, else the cell's
    /// own width).
    pub pitch: Option<f64>,
}

/// The widest pitch `plcchannels rest` takes, mm.
pub const MAX_PITCH: f64 = 500.0;

/// The rest: every channel of `c` not drawn yet, as cells in a row to the right
/// of its last cell on `page`, or at `at`, a pitch apart ([`RestAt`]). No wires.
///
/// # Errors
/// Every channel is drawn, no cell is on the page and no `at`, or a pitch narrower than the cell or over
/// [`MAX_PITCH`].
pub fn plan_rest(
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: Style, c: DeviceId, t: SlotKind, place: RestAt,
) -> Result<ChannelsPlan, CmdError> {
    let at = place.at;
    let tag = crate::devices::tags::tag_words(doc, c);
    let n = channel_count(doc, c);
    let pts = points(doc, c);
    let missing: Vec<u32> = (0..n).filter(|i| !pts.contains_key(i)).collect();
    let first = first_number(doc, c);
    if missing.is_empty() {
        return Err(CmdError::refused(format!("Every channel of {tag} is drawn ({n}).")));
    }
    let cells_of = Cells::of(doc, c, &missing);
    let starter = cells_of.first().ok_or(CmdError::refused("No channel symbol draws its signals."))?;
    let missing: Vec<u32> = cells_of.0.iter().map(|(i, _)| *i).collect();
    let width = cells_of.widest();
    if let Some(p) = place.pitch
        && !(p.is_finite() && p >= width - 1e-6 && p <= MAX_PITCH)
    {
        return Err(CmdError::refused(format!(
            "A pitch of {p} mm does not fit {tag}'s cells: give {width}–{MAX_PITCH} mm (a cell is {width} mm wide)."
        )));
    }
    // The slot's cells on this page: (origin, rotation, width).
    let mut cells: Vec<(Pt, Radians, f64)> = Vec::new();
    for (_, r) in doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.page == page) {
        let Some(st) = crate::devices::tags::rep_starter(doc, r) else { continue };
        if crate::plc::channels::cell_type(st).is_none() {
            continue;
        }
        if let Some((_, pl)) = crate::devices::tags::rep_definition(doc, r) {
            cells.push((pl.origin, pl.rotation, st.size().0));
        }
    }
    cells.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    let last = cells.last().copied();
    // The rightmost point of its terminals on the last cell's line, which the next cell goes clear of.
    let terminal_end = last.and_then(|(q, ..)| {
        let line = draw::runs_of_slot(doc, c, page).into_iter().find(|r| r.spans.iter().any(|(a, b, _)| *a <= q.x && q.x <= *b) && r.right > q.x)?;
        line.last_terminal
    });
    // As the slot's last two cells on the last one's line are spaced, when they are at least a cell apart.
    let drawn_pitch = last.and_then(|(q, ..)| {
        let prev = cells.iter().rev().skip(1).find(|(o, ..)| (o.y - q.y).abs() <= 1.0)?;
        Some(q.x - prev.0.x).filter(|d| *d >= width - 1e-6 && *d <= MAX_PITCH)
    });
    let pitch = place.pitch.or(drawn_pitch);
    let first_width = starter.size().0;
    let first_points = roles_of(starter).len();
    // To the right of the slot's last cell on this page and turned as it is (so they join its frame), else at `at`.
    let (start, rotation) = match at {
        Some(q) => (q, Radians(0.0)),
        None => last
            .map(|(q, rot, w)| {
                let next = q.x + pitch.unwrap_or((w + first_width) / 2.0);
                let half = (first_points as f64 + 1.0) * crate::plc::points::POINT_PITCH / 2.0;
                (Pt::new(terminal_end.map_or(next, |x| next.max(x + half)), q.y), rot)
            })
            .ok_or(CmdError::refused("No cell of this slot is on this page: give `at`, the first cell's place."))?,
    };
    let mut ops = Vec::new();
    let defs = cells_of.definitions(doc, ids, &mut ops)?;
    let mut used = crate::devices::placing::labels_of(doc, c);
    let numbered = numbered_for(doc, c, None);
    let mut x = start.x;
    let mut before = first_width;
    let mut drawn = Vec::new();
    for (k, (i, starter)) in cells_of.0.iter().enumerate() {
        let roles = roles_of(starter);
        let pins = pins_for(doc, Some(c), numbered, *i, &roles, &mut used);
        let j = Join { index: *i, pins: roles.iter().copied().zip(pins).collect(), renumbered: Vec::new() };
        let w = starter.size().0;
        x = match pitch {
            Some(p) => start.x + p * k as f64,
            None if k == 0 => x,
            None => x + before / 2.0 + w / 2.0,
        };
        // Its own terminals stand after its points.
        before = w + 2.0 * (edge::channel_width(doc, c, *i, starter) - w);
        let pl = Placement { origin: Pt::new(x, start.y), rotation, mirror: false, scale: 1.0 };
        let def = defs.get(&starter.key).copied().ok_or(CmdError::refused("No channel symbol draws its signals."))?;
        plan_cell(ids, page, style.clone(), def, starter, c, &j, pl, &mut ops)?;
        drawn.extend(edge::Drawn::of(*i, starter, &pl));
    }
    edge::place_with(doc, ids, page, &style, c, &drawn, true, edge::is_free(doc, page), &mut ops)?;
    Ok(ChannelsPlan { ops, slot: c, tag, ty: t, starter: starter.key, placed: missing, first, pins: Vec::new(), wires: 0, renumbered: false })
}

/// The terminals of slot `c` that go with its channel `index`, just planned by cell `s` at `pl`: its own, and with the
/// slot's last channel those that serve several, as far as there is room for them.
///
/// # Errors
/// A symbol that cannot be built.
pub fn draw_beside(
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: &Style, c: DeviceId, (index, s, pl): (u32, &crate::symbols::Starter, &Placement),
    ops: &mut Vec<Op>,
) -> Result<(), CmdError> {
    let cells: Vec<edge::Drawn> = edge::Drawn::of(index, s, pl).into_iter().collect();
    edge::place_with(doc, ids, page, style, c, &cells, true, edge::is_free(doc, page), ops)?;
    Ok(())
}

/// What `plcchannel` is given (besides its slot).
#[derive(Debug, Clone, Default)]
pub(crate) struct ChannelInput {
    /// The channel number as shown.
    pub channel: Option<u32>,
    /// The 0-based index, standing for `channel` when that is absent.
    pub index: Option<u32>,
    /// `kind`, `signal`, `range`, `min`, `max`, `unit`, `text`, `address`, `plc_variable`, `safety`, `safe` and `not_used` as given,
    /// in that order: null (`None`) clears.
    pub values: Vec<(&'static str, Option<String>)>,
    /// `{role: pin}`; `Some(None)`: given as null.
    pub pins: Option<Option<BTreeMap<String, String>>>,
    /// The channel number a drawn copy moves to, as text; `Some(None)`: given as null.
    pub move_to: Option<Option<String>>,
    /// The drawn copy to move (absent: the last drawn).
    pub connection_point: Option<ConnectionPointId>,
}

/// What `plcchannel` changes.
#[derive(Debug, Clone)]
pub(crate) struct ChannelPlan {
    pub slot: DeviceId,
    /// The channel number as shown.
    pub shown: u32,
    pub ops: Vec<Op>,
    /// Each change in words (`text (none) → "Start"`).
    pub said: Vec<String>,
    /// The slot's tag.
    pub who: String,
}

/// Set the `values` of channel `i` of slot `c`, adding the change to `ops`: each change in words, and whether what the
/// channel carries changed.
fn set_values(
    doc: &Document, ops: &mut Vec<Op>, c: DeviceId, i: u32, values: &[(&'static str, Option<String>)],
) -> Result<(Vec<String>, bool), CmdError> {
    let who = crate::devices::tags::tag_words(doc, c);
    let mut said = Vec::new();
    let mut carries_other = false;
    for (what, given) in values {
        // As the changes before it leave the channel: a kind, then a signal of that kind.
        let now = match crate::plc::edit::current(doc, ops, c).map(|d| d.device_type) {
            Some(ecad_model::DeviceType::PlcSlot(m)) => m,
            _ => return Err(CmdError::refused(format!("{who} is not a PLC slot."))),
        };
        let kind = now.signal_of(i).map(Signal::kind);
        let value = match (given, kind) {
            (None, _) => None,
            // The safe state by what the channel carries.
            (Some(x), _) if *what == signals::SAFE => signals::safe_value_on(doc, c, &now, i, Some(x))?,
            (Some(x), Some(k)) if *what == signals::SIGNAL => Some(signals::signal_named(k, x)?.text()),
            (Some(x), _) if *what == signals::KIND => Some(signals::kind_code(signals::kind_named(x)?).to_string()),
            (Some(x), Some(k)) if [signals::RANGE, signals::MIN, signals::MAX, signals::UNIT].contains(what) => {
                if !k.has_range() {
                    return Err(signals::no_range(k));
                }
                // As it is stored, so that the same said another way (`0 .. 10 BAR`) changes nothing.
                let range = signals::range_with(now.channel(i).and_then(|ch| ch.range.clone()).unwrap_or_default(), what, Some(x))?;
                let mut said = now.clone();
                said.edit_channel(i, |ch| ch.range = Some(range));
                crate::plc::channels::field_in(&said, i, what)
            }
            (Some(x), _) if *what == signals::SAFETY => signals::safety_named(x)?.map(|s| s.word().to_string()),
            (Some(x), _) => ch_value(what, Some(x))?,
        };
        // A tag is unique in its PLC, compared without case.
        if *what == signals::PLC_VARIABLE
            && let Some(tag) = &value
            && let Some(holder) = signals::variable_holder(doc, c, i, tag)
        {
            return Err(CmdError::refused(signals::duplicate_words(doc, tag, holder)));
        }
        let before = crate::plc::channels::field_in(&now, i, what);
        if before != value {
            said.push(format!(
                "{what} {} → {}",
                before.as_deref().map_or("(none)".to_string(), |b| format!("\"{b}\"")),
                value.as_deref().map_or("(none)".to_string(), |a| format!("\"{a}\""))
            ));
            crate::plc::channels::set_field(doc, ops, c, i, what, value.as_deref())?;
            carries_other |= [signals::KIND, signals::SIGNAL].contains(what);
        }
    }
    Ok((said, carries_other))
}

/// `ops`, with the pins laid out for slot `c`'s channels following what those now carry.
fn with_pins_of(doc: &Document, ops: Vec<Op>) -> Result<Vec<Op>, CmdError> {
    let mut all = Vec::new();
    for op in ops {
        all.extend(crate::plc::channels::with_pins(doc, op)?);
    }
    Ok(all)
}

/// `plcchannel {slot, channels, …}`: the same values ([`SHARED`]) for several channels, by the numbers shown, together.
///
/// # Errors
/// No such slot or channel, none given, a value that is one channel's own, or one that does not read for each of them.
pub(crate) fn plan_several(doc: &Document, slot: &str, channels: &[u32], values: &[(&'static str, Option<String>)]) -> Result<ChannelPlan, CmdError> {
    let (c, _) = channel_slot(doc, slot)?;
    let who = crate::devices::tags::tag_words(doc, c);
    let first = first_number(doc, c);
    let shown = *channels.first().ok_or(CmdError::input("`channels` names at least one channel"))?;
    if let Some((what, _)) = values.iter().find(|(what, _)| !SHARED.contains(what)) {
        return Err(CmdError::refused(format!("`{what}` is one channel's own: set it with `channel`. Several take {} together.", SHARED.join(", "))));
    }
    let n = channel_count(doc, c);
    let (mut ops, mut carries, mut changed) = (Vec::new(), false, Vec::new());
    for x in channels.iter().copied().collect::<BTreeSet<u32>>() {
        let i = x.checked_sub(first).filter(|i| *i < n).ok_or_else(|| {
            CmdError::refused(format!("{who} has {n} channels ({first}–{}): there is no channel {x}.", n.saturating_add(first).saturating_sub(1)))
        })?;
        let (said, other) = set_values(doc, &mut ops, c, i, values)?;
        carries |= other;
        if !said.is_empty() {
            changed.push(i);
        }
    }
    if changed.is_empty() {
        return Ok(ChannelPlan { slot: c, shown, ops: Vec::new(), said: Vec::new(), who });
    }
    let said = values.iter().map(|(what, v)| format!("{what} → {}", v.as_deref().map_or("(none)".to_string(), |v| format!("\"{v}\"")))).collect();
    let who = format!("{who} {}", channels_words(first, &changed));
    Ok(ChannelPlan { slot: c, shown, ops: if carries { with_pins_of(doc, ops)? } else { ops }, said, who })
}

/// The values several channels can take together.
const SHARED: [&str; 9] =
    [signals::KIND, signals::SIGNAL, signals::RANGE, signals::MIN, signals::MAX, signals::UNIT, signals::SAFETY, signals::SAFE, signals::NOT_USED];

/// `plcchannel {slot, channel, …}`: one channel's data. `move_to` (a Checks fix) gives the points of one drawn copy of
/// the channel (`connection_point`, or the last-drawn copy) the channel numbered `move_to`.
///
/// # Errors
/// No such slot or channel, a value that does not read, a duplicate tag or pin, or a channel drawn
/// already.
pub(crate) fn plan_channel(doc: &Document, slot: &str, input: &ChannelInput) -> Result<ChannelPlan, CmdError> {
    let (c, _) = channel_slot(doc, slot)?;
    let who = crate::devices::tags::tag_words(doc, c);
    let first = first_number(doc, c);
    let shown = input.channel.or(input.index.map(|i| i.saturating_add(first))).unwrap_or(first);
    let i = shown.checked_sub(first).ok_or_else(|| CmdError::refused(format!("{who}'s channels start at {first}.")))?;
    let n = channel_count(doc, c);
    let pts = points(doc, c);
    if i >= n && !pts.contains_key(&i) {
        return Err(CmdError::refused(format!("{who} has {n} channels ({first}–{}).", (n + first).saturating_sub(1))));
    }
    let mut ops = Vec::new();
    let (mut said, carries_other) = set_values(doc, &mut ops, c, i, &input.values)?;
    if carries_other && input.pins.is_none() {
        ops = with_pins_of(doc, ops)?;
    }
    if let Some(pins) = &input.pins {
        let m = pins.as_ref().ok_or(CmdError::input("`pins` must be {role: pin}"))?;
        let mine = pts.get(&i).cloned().unwrap_or_default();
        let mut labels = crate::devices::placing::labels_of(doc, c);
        for (role, pin) in m {
            let pin = pin.trim();
            if pin.is_empty() || pin.chars().count() > MAX_PIN || pin.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
                return Err(CmdError::refused(format!("A pin is 1 to {MAX_PIN} characters, with no spaces.")));
            }
            let Some((_, tid, old)) = mine.iter().find(|(r, _, _)| ChannelRole::exact(role) == Some(*r)) else {
                return Err(CmdError::refused(format!("Channel {shown} of {who} has no {role} point.")));
            };
            if old == pin {
                continue;
            }
            if labels.contains(pin) {
                let holder = pts.iter().flat_map(|(j, v)| v.iter().map(move |(r, _, l)| (*j, *r, l))).find(|(_, _, l)| *l == pin);
                let what = holder.map_or_else(String::new, |(j, r, _)| format!(" (channel {}, {})", j + first, r.word()));
                return Err(CmdError::refused(format!("{who} already has pin {pin}{what}. Pick another label.")));
            }
            labels.remove(old);
            labels.insert(pin.to_string());
            let term = doc.connection_points().get(tid).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Point))?;
            let after = ConnectionPoint { label: Some(crate::devices::point_label(pin)?), ..term.clone() };
            ops.push(Op::RemoveConnectionPoint { id: *tid, connection_point: term });
            ops.push(Op::AddConnectionPoint { id: *tid, connection_point: after });
            said.push(format!("{role} pin {old} → {pin}"));
        }
    }
    if let Some(to) = &input.move_to {
        let to = match to {
            Some(t) => channel_number(t)?,
            None => return Err(CmdError::refused("`move_to` is a channel number")),
        };
        let j = to.checked_sub(first).ok_or(CmdError::NotFound(ecad_model::Noun::Channel))?;
        if pts.contains_key(&j) {
            return Err(CmdError::refused(format!("Channel {to} of {who} is drawn already.")));
        }
        let copies = crate::plc::copies(doc, c, i);
        let copy = match input.connection_point {
            Some(t) => copies.iter().find(|v| v.contains(&t)).cloned(),
            None => copies.last().cloned(),
        }
        .ok_or(CmdError::refused("That channel has no drawn copy to move."))?;
        for tid in copy {
            let term = doc.connection_points().get(&tid).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Point))?;
            let role = point_of(doc, tid).map(|x| x.1).ok_or(CmdError::refused("Not a channel point."))?;
            let key = crate::plc::channels::key(j, role).ok_or(CmdError::refused("Not a channel point."))?;
            let after = ConnectionPoint { key: Some(key), ..term.clone() };
            ops.push(Op::RemoveConnectionPoint { id: tid, connection_point: term });
            ops.push(Op::AddConnectionPoint { id: tid, connection_point: after });
        }
        said.push(format!("moved to channel {to}"));
    }
    Ok(ChannelPlan { slot: c, shown, ops, said, who })
}

// ---------------------------------------------------------------- a slot's page

/// The first cell's distance from the left of the drawing area, mm.
pub(crate) const LEFT_MM: f64 = 40.0;
/// From one row of cells to the next, mm: a slot's frame (about 40 deep) and 30 clear under it for
/// its rotated channel texts.
pub(crate) const ROW_PITCH_MM: f64 = 70.0;
/// Most characters of a page number `after` names (longer cannot be a page).
const MAX_AFTER: usize = 64;

/// `plc.page.title` filled in for `slot`: `{tag}`, `{plc_type}`, `{channels}`, `{node}`, `{slot_number}`,
/// `{slot_number:02}`.
pub fn title(doc: &Document, slot: DeviceId, ty: SlotKind) -> String {
    let pattern = ecad_model::registry::resolve(doc, &defaults::plc::PAGE_TITLE, ecad_model::registry::Scope::project()).text();
    let (node, slot_number) = match (node::node_ref(doc, slot), node::slot_number_of(doc, slot)) {
        (NodeRef::Node(r), s) => (crate::devices::tags::tag_words(doc, r), s),
        (_, s) => (String::new(), s),
    };
    // Channels of several kinds: how many of each.
    let kinds = crate::plc::edit::slot_of(doc, slot).map(|m| signals::kind_counts((0..m.channel_count()).filter_map(|i| m.signal_of(i))));
    let channels = match kinds {
        Some(k) if k.len() > 1 => signals::counts_words(&k),
        _ if has_channels(doc, slot) => node::channel_count(doc, slot).to_string(),
        _ => String::new(),
    };
    let t = pattern
        .replace("{tag}", &crate::devices::tags::tag_words(doc, slot))
        .replace("{plc_type}", &if ty.body().is_some() { ty.code().to_string() } else { node::type_name_of(doc, slot, ty) })
        .replace("{channels}", &channels)
        .replace("{node}", &node)
        .replace("{slot_number:02}", &slot_number.map(|s| format!("{s:02}")).unwrap_or_default())
        .replace("{slot_number}", &slot_number.map(|s| s.to_string()).unwrap_or_default());
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { crate::devices::tags::tag_words(doc, slot) } else { t }
}

/// Whether `c` has a slot body drawn anywhere.
fn body_drawn(doc: &Document, c: DeviceId) -> bool {
    doc.representations_of(Subject::Device(c))
        .any(|(_, r)| crate::devices::tags::rep_starter(doc, r).is_some_and(|s| SlotKind::of_symbol(s).is_some()))
}

/// What a slot's page shows.
#[derive(Debug, Clone)]
pub struct PageSlot {
    pub slot: DeviceId,
    pub ty: SlotKind,
    /// The slot's tag.
    pub tag: String,
    /// Its channel count (0 without channels).
    pub n: u32,
    /// The channel indexes not drawn yet that a cell draws.
    pub missing: Vec<u32>,
    /// Whether the body is drawn too (it is drawn nowhere yet).
    pub body: bool,
    /// Whether it has terminals of its own not drawn yet, a supply or a common.
    pub terminals: bool,
}

/// The slot `slot` names and what its page will show.
///
/// # Errors
/// No such slot, a node, or one already drawn whole.
pub fn page_slot(doc: &Document, slot: &str) -> Result<PageSlot, CmdError> {
    let slot = crate::devices::tags::device_named(doc, slot)?;
    let tag = crate::devices::tags::tag_words(doc, slot);
    let ty = slot_kind_of(doc, slot).ok_or_else(|| {
        CmdError::refused(match crate::plc::edit::node_of(doc, slot) {
            Some(_) => format!("{tag} is a node, which has no symbol: its slots have the pages."),
            None => format!("{tag} is not a PLC slot."),
        })
    })?;
    let n = node::channel_count(doc, slot);
    let pts = points(doc, slot);
    let missing: Vec<u32> = (0..n).filter(|i| !pts.contains_key(i) && wiring_of(doc, slot, *i).is_some()).collect();
    // A part that says its supplies and commons has those, not the body's.
    let own = edge::own(doc, slot);
    let body = !body_drawn(doc, slot) && ty.drawn_as().is_some() && !own.iter().any(|(_, served)| served.len() != 1);
    let terminals = !edge::not_drawn(doc, slot).is_empty();
    let nothing = missing.is_empty() && !body && !terminals;
    if nothing && doc.representations_of(Subject::Device(slot)).next().is_none() {
        return Err(CmdError::refused(format!("No symbol draws {tag} ({}).", node::type_name_of(doc, slot, ty))));
    }
    if nothing {
        let pages = crate::plc::overview::pages_of(doc, slot);
        let at = pages.first().map(|p| format!(" ({})", crate::references::cables::page_number_words(doc, *p))).unwrap_or_default();
        return Err(CmdError::refused(if n > 0 { format!("All {n} channels of {tag} are drawn{at}.") } else { format!("{tag} is drawn{at}.") }));
    }
    Ok(PageSlot { slot, ty, tag, n, missing, body, terminals })
}

/// The page a slot's new page goes after: `after` (a page number as shown), else the last page on
/// which a slot of the same node is drawn, else the last schematic page.
///
/// # Errors
/// An `after` that names no page.
pub fn after_page(doc: &Document, book: &Book, slot: DeviceId, after: Option<&str>) -> Result<Option<PageId>, CmdError> {
    if let Some(n) = after {
        let n = n.trim();
        if n.is_empty() || n.chars().count() > MAX_AFTER {
            return Err(CmdError::refused("`after` is a page number such as \"107\"."));
        }
        return book
            .order
            .iter()
            .copied()
            .find(|p| book.number(doc, *p) == n)
            .map(Some)
            .ok_or_else(|| CmdError::not_found("page", format!("No page {n}.")));
    }
    // The last page on which a slot of the same node is drawn.
    let mates: Vec<DeviceId> = match node::node_ref(doc, slot) {
        NodeRef::Node(r) => doc.plc_slots(r).collect(),
        NodeRef::None | NodeRef::Missing(_) => Vec::new(),
    };
    let pages: BTreeSet<PageId> =
        mates.iter().flat_map(|c| doc.representations_of(Subject::Device(*c)).map(|(_, r)| r.page).collect::<Vec<_>>()).collect();
    if let Some(p) = book.order.iter().rev().find(|p| pages.contains(p)) {
        return Ok(Some(*p));
    }
    // Else the last schematic (not generated) page.
    Ok(book.order.iter().rev().find(|p| crate::pages::generated::kind_of(doc, **p).is_none()).copied())
}

/// The cells and body of slot page `id` (not yet in the document; `ops` add it), appended to
/// `ops`: cells start [`LEFT_MM`] from the left of the drawing area at 60 % of
/// its height (a slot of outputs alone at 180°, at 40 %), each channel by its own cell; a row wider than the drawing
/// area wraps into further rows [`ROW_PITCH_MM`] apart; the body goes after the last cell, its points on the cells' line.
///
/// # Errors
/// A symbol that cannot be built, or the body's placement refused.
#[allow(clippy::too_many_arguments)]
pub fn plan_page_contents(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, id: PageId, style: Style, pc: &PageSlot, ops: &mut Vec<Op>,
) -> Result<(), CmdError> {
    let doc = ledger.document();
    let (slot, ty) = (pc.slot, pc.ty);
    // The drawing area, in model units.
    let spec = ecad_model::document::sheet::sheet_of(doc, id);
    let k = ecad_model::document::sheet::unit_scale(doc.settings().length_unit);
    // The frame's margins and its block's height.
    let m = ecad_model::document::sheet::margins_of(doc, id);
    let (l, b, r, t) = (
        m.left + 5.0,
        m.bottom + ecad_model::document::sheet::keep_out(doc, id) + 5.0,
        f64::from(spec.width) - m.right - 5.0,
        f64::from(spec.height) - m.top - 5.0,
    );
    let data = crate::plc::edit::slot_of(doc, slot);
    let output = pc.n > 0 && (0..pc.n).all(|i| data.and_then(|m| m.signal_of(i)).is_some_and(crate::plc::address::shows_output));
    let (y0, degrees) = if output { (b + 0.4 * (t - b), 180.0_f64) } else { (b + 0.6 * (t - b), 0.0) };
    let mut x_next = l + LEFT_MM;
    let mut y = y0;
    let mut cell_point: Option<Pt> = None;
    let mut row: Vec<edge::Drawn> = Vec::new();
    if !pc.missing.is_empty() {
        let cells = Cells::of(doc, slot, &pc.missing);
        let defs = cells.definitions(doc, ids, ops)?;
        let mut used = crate::devices::placing::labels_of(doc, slot);
        let numbered = numbered_for(doc, slot, None);
        for (j, (i, starter)) in cells.0.iter().enumerate() {
            let w = starter.size().0;
            let whole = edge::channel_width(doc, slot, *i, starter);
            if j > 0 && x_next + whole > r + 1e-6 {
                y -= ROW_PITCH_MM;
                x_next = l + LEFT_MM;
            }
            let x = x_next + w / 2.0;
            let roles = roles_of(starter);
            let pins = pins_for(doc, Some(slot), numbered, *i, &roles, &mut used);
            let join = Join { index: *i, pins: roles.iter().copied().zip(pins).collect(), renumbered: Vec::new() };
            let pl = Placement { origin: Pt::new(x * k, y * k), rotation: Radians::from(Degrees(degrees)), mirror: false, scale: 1.0 };
            let def = defs.get(&starter.key).copied().ok_or(CmdError::refused("No channel symbol draws its signals."))?;
            plan_cell(ids, id, style.clone(), def, starter, slot, &join, pl, ops)?;
            x_next = x - w / 2.0 + whole;
            row.extend(edge::Drawn::of(*i, starter, &pl));
            let local = starter.definition()?.connection_points.first().map(|td| td.at).unwrap_or(Pt::new(0.0, 0.0));
            cell_point = Some(pl.apply(local));
        }
    }
    // Its supplies, commons and shields: a channel's own after its points, the shared ones after the last channel, or on a
    // row of their own where that one is full.
    if pc.terminals {
        let channels: BTreeSet<u32> = row.iter().map(|x| x.index).collect();
        let apart: Vec<_> =
            edge::not_drawn(doc, slot).into_iter().filter(|(_, served)| !matches!(served, [one] if channels.contains(&u32::from(*one)))).collect();
        let pitch = crate::plc::points::POINT_PITCH;
        let fits = !row.is_empty() && x_next + pitch * apart.len() as f64 <= r + 1e-6;
        edge::place_with(doc, ids, id, &style, slot, &row, fits, |_| true, ops)?;
        if !fits && !apart.is_empty() {
            let def = edge::definition(doc, ids, ops)?;
            if !row.is_empty() {
                y -= ROW_PITCH_MM;
            }
            let top = cell_point.map_or(y + crate::symbols::cells::CELL_TOP, |_| {
                y + if output { -crate::symbols::cells::CELL_TOP } else { crate::symbols::cells::CELL_TOP }
            });
            let mut x = l + LEFT_MM + pitch / 2.0;
            for (t, _) in apart {
                if x > r {
                    y -= ROW_PITCH_MM;
                    x = l + LEFT_MM + pitch / 2.0;
                }
                edge::plan(ids, id, &style, def, slot, t, Pt::new(x * k, top * k), Radians::from(Degrees(degrees)), ops)?;
                x += pitch;
            }
        }
    }
    if pc.body {
        let starter = ty.drawn_as().map(crate::symbols::catalogue::starter).ok_or(CmdError::refused("No body symbol for that type."))?;
        let def = starter.definition()?;
        let (bw, _) = starter.size();
        // Its points on the line of the cells' points (it is the run's power end).
        let local = def.connection_points.first().map(|td| td.at).unwrap_or(Pt::new(0.0, 0.0));
        let rot = Radians::from(Degrees(degrees));
        let x = x_next + bw / 2.0;
        let origin = match cell_point {
            Some(q) => {
                let lp = Placement { origin: Pt::new(0.0, 0.0), rotation: rot, mirror: false, scale: 1.0 }.apply(local);
                Pt::new(x * k, q.y - lp.y)
            }
            None => Pt::new(x * k, y * k),
        };
        let pl = Placement { origin, rotation: rot, mirror: false, scale: 1.0 };
        let plan = crate::devices::placing::plan_place(ledger, ids, high, id, style, starter, pl, crate::devices::placing::Target::Join(slot))?;
        ops.extend(plan.ops);
    }
    Ok(())
}

/// The message of a made slot page.
pub fn page_message(number: &str, title: &str, first: u32, pc: &PageSlot) -> String {
    let what = match (pc.missing.is_empty(), pc.body) {
        (false, _) => format!("{} {}", pc.tag, channels_words(first, &pc.missing)),
        (true, true) => "its body".to_string(),
        (true, false) => format!("{}'s supplies and commons", pc.tag),
    };
    format!("Made page {number} \"{title}\" with {what}.")
}
