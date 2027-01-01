//! The check rows about the PLC, made from its model ([`Plc`]), and the buttons of their fixes. The list of checks keeps the rows and asks for
//! them again when a change reaches a node or slot ([`crate::plc::kept::touched`]). The rules that measure text (an address wider than its
//! cell) take the text look, [`ecad_model::look::Look`], which the caller supplies.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::look::Look;
use ecad_model::{DeviceId, Document};
use serde_json::{Value, json};

use crate::checks::counted::Counted;
use crate::checks::shown::Place;
use crate::checks::{About, Fill, Sentence};
use crate::plc::kept::Plc;
use crate::plc::*;

/// The group a Checks row belongs to: a node (its slots' slot rows) or a slot (its own rows).
type Group = DeviceId;

impl Plc {
    /// The Checks rows about each node and slot that has some, with text measured in `m`.
    pub fn group_rows(&self, doc: &Document, m: &dyn Look) -> BTreeMap<Group, Vec<Check>> {
        let mut on = draw::PageRuns::default();
        let groups: BTreeSet<Group> = self.nodes.keys().chain(self.slots.keys()).copied().collect();
        groups.into_iter().map(|g| (g, self.group_checks(doc, g, &mut on, m))).filter(|(_, rows)| !rows.is_empty()).collect()
    }

    /// How many slots node `r` needs for slot `slot` to be within them: `None` when more would not reach it.
    fn slots_to_reach(r: &NodeData, slot: &SlotData) -> Option<u32> {
        let n = slot.slot_number?.checked_sub(r.first)?.saturating_add(1);
        (n > r.slots && n <= node::MAX_SLOT).then_some(n)
    }

    /// The buttons of a slot outside its node's slots: only those that can do something.
    fn slot_range_fix(&self, r: &NodeData, slot: &SlotData) -> Option<Fix> {
        let (raise, free) = (Self::slots_to_reach(r, slot).is_some(), self.next_free(r.id, slot.ty).is_some());
        (raise || free).then_some(Fix::Plc(slot.id, PlcFix::SlotRange { raise, free }))
    }

    fn group_checks(&self, doc: &Document, g: Group, on: &mut draw::PageRuns, m: &dyn Look) -> Vec<Check> {
        let mut out = Vec::new();
        if let Some(slot) = self.slots.get(&g) {
            self.channel_checks(doc, slot, &mut out);
            Self::common_checks(doc, slot, &mut out);
            // The slot on its pages.
            draw::through_checks(doc, slot.id, &slot.tag, on, m, &mut out);
            let address = |i| if slot.is_not_used(i) { None } else { self.address_of(slot.id, i).0 };
            draw::wide_checks(doc, slot.id, &slot.tag, address, on, m, &mut out);
        }
        if let Some(slot) = self.slots.get(&g)
            && matches!(slot.node, NodeRef::Missing(_))
        {
            out.push(Check {
                kind: Kind::NodeMissing,
                page: slot.page,
                at: None,
                object: Object::Device(slot.id),
                said: Sentence::new("{slot} names a node that is not in the project").with("slot", Fill::own(slot.tag.clone())),
                fix: Some(Fix::Plc(slot.id, PlcFix::NodeMissing)),
            });
        }
        let Some(node) = self.nodes.get(&g) else { return out };
        let mut by_slot: BTreeMap<u32, Vec<&SlotData>> = BTreeMap::new();
        for slot in self.naming.get(&g).into_iter().flatten().filter_map(|c| self.slots.get(c)) {
            match slot.slot_number {
                Some(s) if node.has_slot(slot) => by_slot.entry(s).or_default().push(slot),
                Some(s) => out.push(Check {
                    kind: Kind::SlotRange,
                    page: slot.page,
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot} has slot number {slot_number}; {node} has slots {first}–{last}")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("slot_number", s)
                        .with("node", Fill::name(About::Device(node.id), node.tag.clone()))
                        .with("first", node.first)
                        .with("last", node.last()),
                    fix: self.slot_range_fix(node, slot),
                }),
                None => out.push(Check {
                    kind: Kind::SlotRange,
                    page: slot.page,
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot} is in {node} but has no slot number")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("node", Fill::name(About::Device(node.id), node.tag.clone())),
                    fix: self.slot_range_fix(node, slot),
                }),
            }
        }
        if node.cpu == node.id {
            self.address_checks(doc, node, &mut out);
        }
        let mut cpus: Vec<&SlotData> =
            self.naming.get(&g).into_iter().flatten().filter_map(|c| self.slots.get(c)).filter(|s| s.ty == SlotKind::Cpu).collect();
        cpus.sort_by_key(|s| (s.slot_number.is_none(), s.slot_number, s.id));
        if let Some(second) = cpus.get(1) {
            let tags: Vec<&str> = cpus.iter().map(|s| s.tag.as_str()).collect();
            out.push(Check {
                kind: Kind::SecondCpu,
                page: second.page,
                at: None,
                object: Object::Device(second.id),
                said: Sentence::new("{node} has {n} CPUs: {cpus}")
                    .with("node", Fill::name(About::Device(node.id), node.tag.clone()))
                    .with("n", cpus.len())
                    .with("cpus", Fill::names(cpus.iter().map(|s| About::Device(s.id)), tags.join(", "))),
                fix: None,
            });
        }
        for (s, mut slots) in by_slot {
            if slots.len() < 2 {
                continue;
            }
            slots.sort_by(|a, b| (a.tag.as_str(), a.id).cmp(&(b.tag.as_str(), b.id)));
            // By their own tags: one slot number is one name where the project names slots by their slot number.
            let names: Vec<String> =
                slots.iter().map(|c| doc.devices().get(&c.id).and_then(ecad_model::Device::tag_shown).unwrap_or_else(|| c.tag.clone())).collect();
            for later in slots.iter().skip(1) {
                out.push(Check {
                    kind: Kind::SlotTwice,
                    page: later.page,
                    at: None,
                    object: Object::Device(later.id),
                    said: Sentence::new("{node} slot {slot_number} is given to {slots}")
                        .with("node", Fill::name(About::Device(node.id), node.tag.clone()))
                        .with("slot_number", s)
                        .with("slots", Fill::names(slots.iter().map(|c| About::Device(c.id)), names.join(", "))),
                    fix: self.next_free(node.id, later.ty).map(|_| Fix::Plc(later.id, PlcFix::NextFreeSlot)),
                });
            }
        }
        out
    }

    /// Rows of one slot: a common with no wire, drawn or not, though a channel it serves is used.
    fn common_checks(doc: &Document, slot: &SlotData, out: &mut Vec<Check>) {
        use ecad_model::objects::slot_terminals::TerminalRole;
        let commons: Vec<_> = terminals::own(doc, slot.id).into_iter().filter(|(x, _)| x.role == TerminalRole::Common).collect();
        if commons.is_empty() {
            return;
        }
        let conn = doc.connectivity();
        let points: BTreeMap<&str, ecad_model::ConnectionPointId> =
            doc.connection_points_of(slot.id).filter_map(|(t, x)| Some((x.label.as_deref()?, t))).collect();
        for (x, served) in commons {
            let used: Vec<u16> =
                served.iter().copied().filter(|i| slot.chans.get(&u32::from(*i)).is_some_and(|ch| ch.used && !ch.not_used)).collect();
            let point = points.get(x.name.as_str()).copied();
            if used.is_empty() || point.is_some_and(|t| is_wired(conn, t)) {
                continue;
            }
            let shown = point.and_then(|t| doc.representations_showing(t).next());
            out.push(Check {
                kind: Kind::CommonUnwired,
                page: shown.map(|(_, r)| r.page).or(slot.page),
                at: shown.and_then(|(_, r)| crate::devices::tags::rep_definition(doc, r)).map(|(_, pl)| pl.origin),
                object: Object::Device(slot.id),
                said: match used.as_slice() {
                    [one] => Sentence::new("{slot} common {terminal} has no wire; its channel {channel} is used")
                        .with("channel", u32::from(*one).saturating_add(slot.first)),
                    _ => Sentence::new("{slot} common {terminal} has no wire; its channels {channels} are used")
                        .with("channels", Fill::own(terminals::served_words(doc, slot.id, &used))),
                }
                .with("slot", Fill::own(slot.tag.clone()))
                .with("terminal", Fill::own(x.name.to_string())),
                fix: None,
            });
        }
    }

    /// Rows of one slot: a channel drawn twice, beyond the count, or by a
    /// symbol for another kind of channel. None for a channel stated not used.
    fn channel_checks(&self, doc: &Document, slot: &SlotData, out: &mut Vec<Check>) {
        let first = channels::first_number(doc, slot.id);
        let place = |rid: ecad_model::RepresentationId| -> String {
            let Some(r) = doc.representations().get(&rid) else { return "?".into() };
            let at = crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| pl.origin);
            at.and_then(|a| ecad_model::connectivity::wiring::place(doc, r.page, a))
                .map_or_else(|| crate::references::cables::page_number_words(doc, r.page), |p| p.text(doc.settings().reference_style()))
        };
        let mut highest: Option<u32> = None;
        for (i, ch) in slot.chans.iter().filter(|(_, ch)| !ch.not_used) {
            if let Some(range) = ch.range.as_ref().filter(|_| slot.has_flat_range(*i)) {
                out.push(Check {
                    kind: Kind::ChannelRange,
                    page: ch.cells.first().map(|(_, page, _)| *page).or(slot.page),
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot} channel {channel}: the minimum and maximum of {range} are the same")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("channel", i + first)
                        .with("range", range.to_string()),
                    fix: None,
                });
            }
            if ch.points.is_empty() {
                continue;
            }
            if ch.cells.len() > 1 {
                let places: Vec<String> = ch.cells.iter().take(4).map(|(r, _, _)| place(*r)).collect();
                let (r, page, _) = ch.cells.get(1).copied().unwrap_or((ch.cells[0].0, ch.cells[0].1, None));
                let _ = r;
                out.push(Check {
                    kind: Kind::ChannelTwice,
                    page: Some(page),
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot} channel {channel} is drawn twice ({places})")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("channel", i + first)
                        .with("places", Fill::names(ch.cells.iter().map(|(r, _, _)| About::Symbol(*r)), places.join(", "))),
                    fix: Some(Fix::Plc(slot.id, PlcFix::ChannelTwice(*i))),
                });
            }
            if *i >= slot.channels {
                highest = Some(highest.map_or(*i, |h| h.max(*i)));
            }
            // How a temperature is wired is the person's choice; an input drawn as an output is not.
            let kind = slot.signal(*i).map(Signal::kind);
            for (_, page, w) in &ch.cells {
                if let (Some(w), Some(kind)) = (w, kind)
                    && w.kind() != kind
                {
                    out.push(Check {
                        kind: Kind::ChannelType,
                        page: Some(*page),
                        at: None,
                        object: Object::Device(slot.id),
                        said: Sentence::new("{slot} channel {channel} is {noun}; it is drawn as {drawn}")
                            .with("slot", Fill::own(slot.tag.clone()))
                            .with("channel", i + first)
                            .with("noun", Fill::Word(signals::kind_noun(kind)))
                            .with("drawn", Fill::Word(signals::kind_noun(w.kind()))),
                        fix: None,
                    });
                }
            }
        }
        if let Some(h) = highest {
            out.push(Check {
                kind: Kind::ChannelOver,
                page: slot.page,
                at: None,
                object: Object::Device(slot.id),
                said: Sentence::new("{slot} has channel {channel} drawn; it has {n} channels")
                    .with("slot", Fill::own(slot.tag.clone()))
                    .with("channel", h + first)
                    .with("n", slot.channels),
                fix: (h < node::MAX_CHANNELS).then_some(Fix::Plc(slot.id, PlcFix::ChannelOver(h))),
            });
        }
    }

    /// Rows of the nodes of one CPU, the one of node `node`: blocks that overlap or overflow, an address
    /// given twice.
    fn address_checks(&self, doc: &Document, node: &NodeData, out: &mut Vec<Check>) {
        let slots: Vec<&SlotData> = self.by_cpu.get(&node.id).into_iter().flatten().flat_map(|n| self.slots_of(*n)).collect();
        for slot in &slots {
            if self.blocks.get(&slot.id).is_some_and(|b| b.overflow) {
                out.push(Check {
                    kind: Kind::AddressOverflow,
                    page: slot.page,
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot}'s block passes byte {byte}")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("byte", address::MAX_BYTE),
                    fix: Some(Fix::Plc(slot.id, PlcFix::Unpin)),
                });
            }
        }
        for output in [false, true] {
            let spans: Vec<(&SlotData, (u32, u32))> = slots
                .iter()
                .filter_map(|c| {
                    let b = self.blocks.get(&c.id)?;
                    Some((*c, if output { b.output? } else { b.input? }))
                })
                .collect();
            let free = spans.iter().map(|(_, (a, b))| a.saturating_add(*b)).max().unwrap_or(0);
            // The row goes on the later slot in node and slot order, naming the first earlier one it overlaps. One that
            // starts after all before it end overlaps none.
            let mut end = 0;
            for (k, (later, (s, n))) in spans.iter().enumerate() {
                let clear = *s >= end;
                end = end.max(s.saturating_add(*n));
                if clear {
                    continue;
                }
                let style = later.style.unwrap_or(address::Style::None);
                let earlier = spans.iter().take(k).find(|(_, (s2, n2))| s2.saturating_add(*n2) > *s && *s2 < s.saturating_add(*n));
                if let Some((e, span)) = earlier {
                    let dir = Fill::Word(if output { "outputs" } else { "inputs" });
                    out.push(Check {
                        kind: Kind::AddressOverlap,
                        page: later.page,
                        at: None,
                        object: Object::Device(later.id),
                        said: Sentence::new("{later} {dir} {block} overlap {earlier} {dir} {earlier_block} ({node})")
                            .with("later", Fill::own(later.tag.clone()))
                            .with("dir", dir)
                            .with("block", address::block_words(style, output, (*s, *n)))
                            .with("earlier", Fill::name(About::Device(e.id), e.tag.clone()))
                            .with("earlier_block", address::block_words(style, output, *span))
                            .with("node", Fill::name(About::Device(node.id), node.tag.clone())),
                        fix: Some(Fix::Plc(later.id, PlcFix::Overlap { output, free })),
                    });
                }
            }
        }
        // An address given twice on this CPU (at least one of them typed).
        // One address however it is written: `%I2.0` and `I2.0`.
        let mut seen: BTreeMap<String, (String, Vec<(&SlotData, u32, bool)>)> = BTreeMap::new();
        for slot in &slots {
            let typed: BTreeSet<u32> = slot.chans.iter().filter(|(_, ch)| ch.typed.is_some()).map(|(i, _)| *i).collect();
            for i in 0..slot.channels.max(slot.chans.keys().next_back().map_or(0, |x| x + 1)) {
                if slot.is_not_used(i) {
                    continue;
                }
                let (a, t) = self.address_of(slot.id, i);
                // A channel that goes both ways has an output address beside its input one.
                let both = slot.signal(i).is_some_and(|s| s.direction() == Direction::Both);
                let second = if both { self.automatic(slot.id, i, true).map(|a| (a, false)) } else { None };
                for (a, t) in a.map(|a| (a, t || typed.contains(&i))).into_iter().chain(second) {
                    seen.entry(addressing::same_address(&a)).or_insert_with(|| (a, Vec::new())).1.push((slot, i, t));
                }
            }
        }
        for (a, who) in seen.into_values() {
            if who.len() < 2 || !who.iter().any(|(_, _, t)| *t) {
                continue;
            }
            let words: Vec<Sentence> = who
                .iter()
                .take(4)
                .map(|(c, i, t)| {
                    if *t { Sentence::new("{slot} channel {channel} (typed)") } else { Sentence::new("{slot} channel {channel}") }
                        .with("slot", Fill::name(About::Device(c.id), c.tag.clone()))
                        .with("channel", i + channels::first_number(doc, c.id))
                })
                .collect();
            if let Some((c, i, _)) = who.iter().find(|(_, _, t)| *t) {
                out.push(Check {
                    kind: Kind::AddressTwice,
                    page: c.page,
                    at: None,
                    object: Object::Device(c.id),
                    said: Sentence::new("{address} is the address of {channels}").with("address", a).with("channels", Fill::Saids(words)),
                    fix: Some(Fix::Plc(c.id, PlcFix::ClearTyped(*i))),
                });
            }
        }
    }

    /// The Checks rows about them together: how many are in no node or have no address, and the names channels share.
    pub(crate) fn project_rows(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let n = self.no_node.len();
        if n > 0 {
            let said = if n == 1 { Sentence::new("1 PLC slot is in no node") } else { Sentence::new("{n} PLC slots are in no node").with("n", n) };
            let of: Counted = self.no_node.iter().map(|c| About::Device(*c)).collect();
            out.push(Check {
                kind: Kind::NoNode,
                page: None,
                at: None,
                object: Object::None,
                said: said.counting(of),
                fix: Some(Fix::Plc(DeviceId(0), PlcFix::NoNode)),
            });
        }
        out.extend(self.signal_checks());
        let n = self.no_address.values().map(Vec::len).sum::<usize>();
        if n > 0 {
            let said =
                if n == 1 { Sentence::new("1 used channel has no address") } else { Sentence::new("{n} used channels have no address").with("n", n) };
            let channels = self.no_address.values().flatten();
            let of: Counted = channels.flat_map(|(c, i)| [Place::About(About::Device(*c)), Place::Channel(*c, *i)]).collect();
            out.push(Check {
                kind: Kind::NoAddress,
                page: None,
                at: None,
                object: Object::None,
                said: said.counting(of),
                fix: Some(Fix::Plc(DeviceId(0), PlcFix::NoAddress)),
            });
        }
        out
    }

    /// Rows: a tag two channels
    /// of one PLC share (possible after a merge or a raw `setprop`), and a tag an export leaves
    /// out. Worked out from the kept model when asked; bounded by its channels.
    fn signal_checks(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let format: &dyn tagtable::TagFormat = &tagtable::GenericCsv;
        let mut by_plc: BTreeMap<Option<DeviceId>, BTreeMap<String, Vec<(&SlotData, u32)>>> = BTreeMap::new();
        for slot in self.slots.values().filter(|c| c.has_channels) {
            let plc = self.cpu_of(slot);
            for (i, ch) in slot.chans.iter().filter(|(_, ch)| !ch.not_used) {
                let Some(t) = &ch.plc_variable else { continue };
                by_plc.entry(plc).or_default().entry(signals::name_key(t)).or_default().push((slot, *i));
                if !format.name_ok(t) {
                    out.push(Check {
                        kind: Kind::PlcVariableChars,
                        page: slot.page,
                        at: None,
                        object: Object::Device(slot.id),
                        said: Sentence::new("{slot} channel {channel}").with("slot", Fill::own(slot.tag.clone())).with("channel", i + slot.first),
                        fix: Some(Fix::Plc(slot.id, PlcFix::Rename(*i))),
                    });
                }
            }
        }
        for tags in by_plc.values() {
            for holders in tags.values().filter(|h| h.len() > 1) {
                let words = |(c, i): &(&SlotData, u32)| {
                    Sentence::new("{slot} channel {channel}")
                        .with("slot", Fill::name(About::Device(c.id), c.tag.clone()))
                        .with("channel", i + c.first)
                };
                for (k, h) in holders.iter().enumerate() {
                    let others: Vec<Sentence> = holders.iter().enumerate().filter(|(j, _)| *j != k).take(3).map(|(_, o)| words(o)).collect();
                    let tag = h.0.chans.get(&h.1).and_then(|x| x.plc_variable.clone()).unwrap_or_default();
                    out.push(Check {
                        kind: Kind::PlcVariableTwice,
                        page: h.0.page,
                        at: None,
                        object: Object::Device(h.0.id),
                        said: Sentence::new("{channel}: \"{tag}\" is also the PLC variable of {others}")
                            .with("channel", words(h))
                            .with("tag", tag)
                            .with("others", Fill::Saids(others)),
                        fix: Some(Fix::Plc(h.0.id, PlcFix::Rename(h.1))),
                    });
                }
            }
        }
        out
    }

    /// The buttons of a PLC Checks row's fix, each a label, a command and its parameters. The parameters stay
    /// JSON: they are another command's params (`plcslot`, `plcchannel`, `plcaddress`, `setprop`), as a Checks
    /// row's fix carries them. Empty when the row's slot is gone.
    pub(crate) fn fix_commands(&self, c: DeviceId, fix: PlcFix) -> Vec<(String, &'static str, Value)> {
        let tag = self.tag_of(c);
        match fix {
            PlcFix::NextFreeSlot => {
                let Some(slot) = self.slots.get(&c) else { return Vec::new() };
                let NodeRef::Node(r) = slot.node else { return Vec::new() };
                match self.next_free(r, slot.ty) {
                    Some(s) => vec![(format!("Move {tag} to slot {s}"), "plcslot", json!({"slot": c.hex(), "slot_number": s}))],
                    None => Vec::new(),
                }
            }
            PlcFix::NodeMissing => vec![
                (format!("Put {tag} in node…"), "plcslot", json!({"slot": c.hex()})),
                ("Take out of node".to_string(), "plcslot", json!({"slot": c.hex(), "node": null})),
            ],
            PlcFix::SlotRange { .. } => {
                let Some(slot) = self.slots.get(&c) else { return Vec::new() };
                let NodeRef::Node(r) = slot.node else { return Vec::new() };
                let Some(node) = self.nodes.get(&r) else { return Vec::new() };
                let mut out = Vec::new();
                if let Some(n) = Self::slots_to_reach(node, slot) {
                    out.push((
                        format!("Raise {} to {n} slots", node.tag),
                        "setprop",
                        json!({"device": r.hex(), "key": crate::defaults::plc::SLOTS.key, "value": n.to_string()}),
                    ));
                }
                if let Some(s) = self.next_free(r, slot.ty) {
                    out.push((format!("Move to slot {s}"), "plcslot", json!({"slot": c.hex(), "slot_number": s})));
                }
                out
            }
            PlcFix::ChannelTwice(i) => {
                let Some(slot) = self.slots.get(&c) else { return Vec::new() };
                let free = (0..channels::MAX_INDEX).find(|j| !slot.chans.get(j).is_some_and(|x| !x.points.is_empty())).unwrap_or(0);
                let (first, i_shown) = (self.first_of(c), i);
                vec![(
                    format!("Move to channel {}", free + first),
                    "plcchannel",
                    json!({"slot": c.hex(), "channel": i_shown + first, "move_to": free + first}),
                )]
            }
            PlcFix::ChannelOver(h) => {
                let n = h.saturating_add(1);
                if n > node::MAX_CHANNELS {
                    return Vec::new();
                }
                vec![(format!("Raise to {n} channels"), "setprop", json!({"device": c.hex(), "key": node::CHANNELS_KEY, "value": n.to_string()}))]
            }
            PlcFix::Overlap { output, free } => {
                let start = if output { "output_start" } else { "input_start" };
                vec![
                    (format!("Move {tag} after the others (pin at byte {free})"), "plcaddress", json!({"slot": c.hex(), start: free})),
                    (format!("Unpin {tag}"), "plcaddress", json!({"slot": c.hex(), start: null})),
                ]
            }
            PlcFix::Unpin => vec![(format!("Unpin {tag}"), "plcaddress", json!({"slot": c.hex(), "input_start": null, "output_start": null}))],
            PlcFix::ClearTyped(i) => {
                let first = self.first_of(c);
                vec![("Clear the typed address".to_string(), "plcchannel", json!({"slot": c.hex(), "channel": i + first, "address": null}))]
            }
            PlcFix::NoAddress => self
                .nodes_by_tag()
                .into_iter()
                .filter(|r| self.no_address.contains_key(&r.id))
                .map(|r| (format!("Set {}'s address style", r.tag), "plcaddress", json!({"node": r.id.hex(), "style": "byte.bit"})))
                .collect(),
            PlcFix::Rename(_) => Vec::new(),
            PlcFix::NoNode => {
                self.no_node_by_tag().into_iter().map(|c| (format!("Put {} in node…", self.tag_of(c)), "plcslot", json!({"slot": c.hex()}))).collect()
            }
        }
    }

    /// The first channel number of slot `c` as the model last read it.
    fn first_of(&self, c: DeviceId) -> u32 {
        self.slots.get(&c).map_or(0, |x| x.first)
    }
}
