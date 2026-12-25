//! The PLC model, built from scratch when a change reaches a node or slot ([`touched`]; see [`super`]). The rules that measure text
//! (an address wider than its cell) take the text look, [`ecad_model::look::Look`], which the
//! caller supplies.

use std::collections::{BTreeMap, BTreeSet};

use crate::checks::{About, Fill, Sentence};
use ecad_model::document::effect::Effect;
use ecad_model::{DeviceId, Document, ObjectRef};
use serde_json::{Value, json};

use crate::plc::commands::racks::{AddressRange, CardPlan, RackEntry, RackPlan};
use crate::plc::*;
use ecad_model::look::Look;

/// Whether any of `effects` can change the model, looked up in `doc` (the state before them, then the state after). Those
/// that say so by themselves (the project's own data) are asked before those whose devices and nets have to be looked up,
/// and each net is gone through once, however many of its devices and wires they name.
pub(crate) fn touched(doc: &Document, effects: &ecad_model::document::effect::Effects<'_>) -> bool {
    use Effect as E;
    let clear = std::cell::RefCell::new(BTreeSet::new());
    let looked_up = |e: &Effect<'_>| {
        matches!(e, E::Device { .. } | E::DeviceDefinition { .. } | E::ConnectionPoint { .. } | E::Rep { .. } | E::Item { .. } | E::Wire { .. })
    };
    effects.iter().filter(|e| !looked_up(e)).any(|e| touches(doc, e, &clear))
        || effects.iter().filter(|e| looked_up(e)).any(|e| touches(doc, e, &clear))
}

/// Whether `effect` can change the model: a node or slot, a point or symbol of one, what the nets at its channels reach, a
/// page it is drawn on, or what they all inherit. `clear` holds the nets already found to reach none.
fn touches(doc: &Document, effect: &Effect<'_>, clear: &std::cell::RefCell<BTreeSet<ecad_model::connectivity::NetKey>>) -> bool {
    let is = |c: DeviceId| card_type_of(doc, c).is_some();
    let typed = |d: &ecad_model::Device| CardType::of_type(&d.device_type).is_some();
    let drawn = |r: &ecad_model::Representation| matches!(r.subject, ecad_model::Subject::Device(c) if is(c));
    let conn = doc.connectivity();
    let on_net = |n: ecad_model::Node| {
        let Some(id) = conn.net_of(&n).filter(|id| clear.borrow_mut().insert(*id)) else { return false };
        conn.net(id).is_some_and(|n| n.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device()).any(is))
    };
    let at = |t: ecad_model::ConnectionPointId| on_net(ecad_model::Node::ConnectionPoint(t));
    let wired = |c: DeviceId| doc.connection_points_of(c).any(|(t, _)| at(t));
    match effect {
        Effect::Device { before: Some(b), after: Some(a), id } if b.only_text_differs(a) => is(*id),
        Effect::Device { id, before, after } => is(*id) || before.iter().chain(after.iter()).any(|d| typed(d)) || wired(*id),
        Effect::DeviceDefinition { id, .. } => is(*id) || wired(*id),
        Effect::Prop { object: ObjectRef::Device(id), .. } => is(*id),
        Effect::ConnectionPoint { id, before, after } => at(*id) || before.iter().chain(after.iter()).filter_map(|t| t.device()).any(is),
        Effect::Rep { before, after, .. } => before.iter().chain(after.iter()).any(|r| drawn(r)),
        Effect::Item { id, .. } => doc.representation_of_item(*id).is_some_and(|(_, r)| drawn(r)),
        Effect::Wire { before: Some(b), after: Some(a), .. } if b.ends == a.ends => false,
        Effect::Wire { before, after, .. } => before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()).any(|t| at(*t)),
        Effect::Aid { id, before, after } => {
            let named = before.iter().chain(after.iter()).filter_map(|a| a.continuation_name());
            doc.connection_points_of(*id).any(|(t, _)| at(t))
                || named.into_iter().any(|n| on_net(ecad_model::Node::Name(ecad_model::connectivity::name_key(n.as_str()))))
        }
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, .. }
        | Effect::Page { .. }
        | Effect::Folder { .. }
        | Effect::Definition { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. } => true,
        Effect::Style { catalogue, .. } => {
            !matches!(catalogue, ecad_model::StyleCatalogue::Wire | ecad_model::StyleCatalogue::Cable | ecad_model::StyleCatalogue::Gland)
        }
        Effect::Prop { .. }
        | Effect::Layer { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Version { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// The kept PLC model.
#[derive(Debug, Clone, Default)]
pub struct Plc {
    pub racks: BTreeMap<DeviceId, RackData>,
    pub cards: BTreeMap<DeviceId, CardData>,
    /// The cards whose `plc.rack` holds each ID (valid or not): a rack's cards without a scan.
    pub naming: BTreeMap<DeviceId, BTreeSet<DeviceId>>,
    /// Checks rows by group, worked out for the groups an update touched.
    checks: BTreeMap<Group, Vec<Check>>,
    /// Cards in no rack (the `unracked` count row).
    unracked: BTreeSet<DeviceId>,
    /// The nodes of each CPU, its own first; a node with no CPU is alone.
    pub nodes: BTreeMap<DeviceId, Vec<DeviceId>>,
    /// Each racked card's address block, worked out per CPU.
    pub blocks: BTreeMap<DeviceId, address::Block>,
    /// Used channels without an address, by rack (the `no-address` count row).
    no_address: BTreeMap<Group, usize>,
    /// How many lines each I/O row prints on, by card: the I/O page's sheets are counted from these, with no row made.
    pub(crate) lines: BTreeMap<DeviceId, Vec<usize>>,
}

impl PartialEq for Plc {
    fn eq(&self, o: &Self) -> bool {
        self.racks == o.racks
            && self.cards == o.cards
            && self.naming == o.naming
            && self.checks == o.checks
            && self.unracked == o.unracked
            && self.nodes == o.nodes
            && self.blocks == o.blocks
            && self.no_address == o.no_address
            && self.lines == o.lines
    }
}

impl Plc {
    /// The whole model, from scratch (open, reload, first show), with text measured in `m`.
    pub fn build_with(doc: &Document, m: &dyn Look) -> Plc {
        let mut p = Plc::read(doc, m);
        p.lines = p.cards.values().map(|c| (c.id, iolist::line_counts(doc, &p, c))).collect();
        p
    }

    /// The model but for its line counts, from scratch.
    pub(crate) fn read(doc: &Document, m: &dyn Look) -> Plc {
        let mut p = Plc::default();
        let all: Vec<DeviceId> = doc.tagged().map(|(_, c)| c).collect();
        let mut groups = BTreeSet::new();
        for c in all {
            p.set(doc, c, &mut groups);
        }
        // A node's addresses follow those of its CPU's other nodes, so every block is there before any is checked.
        let cpus: BTreeSet<DeviceId> = p.racks.values().map(|r| r.cpu).collect();
        for cpu in cpus {
            p.nodes.insert(cpu, rack::nodes_of(doc, cpu));
            p.blocks.extend(address::blocks(doc, cpu));
        }
        for g in groups {
            p.set_checks(doc, g, m);
        }
        p
    }

    /// Add device `c` (a rack, a card, or neither) and note the check groups it touches.
    fn set(&mut self, doc: &Document, c: DeviceId, groups: &mut BTreeSet<Group>) {
        let ty = doc.devices().get(&c).and_then(|_| card_type_of(doc, c));
        let Some(ty) = ty else { return };
        let tag = crate::devices::tags::tag_words(doc, c);
        let page = first_page(doc, c);
        groups.insert(c);
        let device = doc.devices().get(&c);
        let text = |k: &str| device.and_then(|d| d.get(k)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        if ty.is_rack() {
            let (first, slots) = rack::slot_range(doc, c);
            self.racks.insert(
                c,
                RackData {
                    id: c,
                    cpu: rack::cpu_of(doc, c),
                    tag,
                    ty,
                    first,
                    slots,
                    page,
                    description: overview::description(doc, c),
                    manufacturer_part_no: text("manufacturer_part_no"),
                    manufacturer: text("manufacturer"),
                    location: crate::locations::resolve(doc, c).value,
                    network: edit::station_of(doc, c).and_then(|s| s.network.as_ref()).map(ToString::to_string),
                    address: edit::station_of(doc, c).and_then(|s| s.address.as_ref()).map(ToString::to_string),
                },
            );
            return;
        }
        let r = rack::rack_ref(doc, c);
        if let RackRef::Rack(x) | RackRef::Missing(x) = r {
            self.naming.entry(x).or_default().insert(c);
            groups.insert(x);
        }
        if r == RackRef::None {
            self.unracked.insert(c);
        }
        let channels = rack::channel_count(doc, c);
        let module = edit::module_of(doc, c);
        let chans = channel_data(doc, c);
        let listed = channels.max(chans.last_key_value().map_or(0, |(i, _)| i.saturating_add(1)));
        let layout = module.map(|m| address::Layout::new(m, address::ChannelBytes::of(doc, c)));
        self.cards.insert(
            c,
            CardData {
                id: c,
                tag,
                ty,
                type_name: rack::type_name_of(doc, c, ty),
                rack: r,
                slot: rack::slot_of(doc, c),
                channels,
                has_channels: rack::has_channels(doc, c),
                page,
                manufacturer_part_no: text("manufacturer_part_no"),
                manufacturer: text("manufacturer"),
                chans,
                first: channels::first_number(doc, c),
                safety: crate::plc::signals::safety_of(doc, c),
                description: overview::description(doc, c),
                kind: overview::kind_sentence(doc, c, ty),
                signals: (0..listed).map(|i| module.and_then(|m| m.signal_of(i)).cloned()).collect(),
                places: (0..listed).map(|i| layout.as_ref().map(|l| l.places(i)).unwrap_or_default()).collect(),
                style: match r {
                    RackRef::Rack(x) => Some(address::Style::of_card(doc, x, c)),
                    RackRef::None | RackRef::Missing(_) => None,
                },
                safe_defaults: signals::SafeDefaults::of(doc, c),
            },
        );
    }

    /// The node card `card` is a slot of, when it is in one the project has.
    pub fn node_of(&self, card: &CardData) -> Option<&RackData> {
        match card.rack {
            RackRef::Rack(r) => self.racks.get(&r),
            RackRef::None | RackRef::Missing(_) => None,
        }
    }

    /// The node whose CPU card `card`'s channels belong to; `None` for a card in no node.
    pub fn cpu_of(&self, card: &CardData) -> Option<DeviceId> {
        self.node_of(card).map(|r| r.cpu)
    }

    /// Work out group `g`'s Checks rows.
    fn set_checks(&mut self, doc: &Document, g: Group, m: &dyn Look) {
        if self.racks.contains_key(&g) {
            let n = self.no_address_of(g);
            if n > 0 {
                self.no_address.insert(g, n);
            }
        }
        let rows = self.group_checks(doc, g, m);
        if !rows.is_empty() {
            self.checks.insert(g, rows);
        }
    }

    /// The address of channel `i` of card `c` as shown (typed, else automatic) and whether typed.
    pub fn address_of(&self, c: DeviceId, i: u32) -> (Option<String>, bool) {
        let Some(card) = self.cards.get(&c) else { return (None, false) };
        if let Some(t) = card.chans.get(&i).and_then(|x| x.typed.clone()) {
            return (Some(t), true);
        }
        (self.automatic(c, i, card.signal(i).is_some_and(address::shows_output)), false)
    }

    /// The automatic address of channel `i` of card `c` (`output`: its output address).
    pub fn automatic(&self, c: DeviceId, i: u32, output: bool) -> Option<String> {
        let card = self.cards.get(&c)?;
        let style = card.style?;
        let b = self.blocks.get(&c)?;
        let slot = card.slot?;
        let (input, out) = card.places.get(usize::try_from(i).ok()?).copied()?;
        address::automatic(style, b, slot, if output { out } else { input }?, i.saturating_add(card.first), output)
    }

    /// Used channels of rack `r`'s cards with no address.
    fn no_address_of(&self, r: DeviceId) -> usize {
        let mut n = 0;
        for card in self.cards_of(r) {
            for (i, ch) in &card.chans {
                if ch.used && !ch.not_used && self.address_of(card.id, *i).0.is_none() {
                    n += 1;
                }
            }
        }
        n
    }

    fn tag_of(&self, c: DeviceId) -> String {
        self.cards.get(&c).map(|x| x.tag.clone()).or_else(|| self.racks.get(&c).map(|x| x.tag.clone())).unwrap_or_else(|| "?".into())
    }

    /// The next free slot of rack `r` in the model.
    pub(crate) fn next_free(&self, r: DeviceId) -> Option<u32> {
        let rack = self.racks.get(&r)?;
        let taken: BTreeSet<u32> = self.naming.get(&r).into_iter().flatten().filter_map(|c| self.cards.get(c)).filter_map(|c| c.slot).collect();
        (rack.first..rack.first.saturating_add(rack.slots)).find(|s| !taken.contains(s))
    }

    /// How many slots rack `r` needs for card `card` to be within them: `None` when more would not reach it.
    fn slots_to_reach(r: &RackData, card: &CardData) -> Option<u32> {
        let n = card.slot?.checked_sub(r.first)?.saturating_add(1);
        (n > r.slots && n <= rack::MAX_SLOT).then_some(n)
    }

    /// The buttons of a card outside its rack's slots: only those that can do something.
    fn slot_range_fix(&self, r: &RackData, card: &CardData) -> Option<Fix> {
        let (raise, free) = (Self::slots_to_reach(r, card).is_some(), self.next_free(r.id).is_some());
        (raise || free).then_some(Fix::Plc(card.id, PlcFix::SlotRange { raise, free }))
    }

    fn group_checks(&self, doc: &Document, g: Group, m: &dyn Look) -> Vec<Check> {
        let mut out = Vec::new();
        if let Some(card) = self.cards.get(&g) {
            self.channel_checks(doc, card, &mut out);
            // The card on its pages.
            draw::through_checks(doc, card.id, &card.tag, m, &mut out);
            draw::wide_checks(doc, card.id, &card.tag, |i| if card.is_not_used(i) { None } else { self.address_of(card.id, i).0 }, m, &mut out);
        }
        if let Some(card) = self.cards.get(&g)
            && matches!(card.rack, RackRef::Missing(_))
        {
            out.push(Check {
                kind: Kind::RackMissing,
                page: card.page,
                at: None,
                object: Object::Device(card.id),
                said: Sentence::new("{card} names a node that is not in the project").with("card", Fill::own(card.tag.clone())),
                fix: Some(Fix::Plc(card.id, PlcFix::RackMissing)),
            });
        }
        let Some(rack) = self.racks.get(&g) else { return out };
        let mut by_slot: BTreeMap<u32, Vec<&CardData>> = BTreeMap::new();
        let last = rack.first.saturating_add(rack.slots).saturating_sub(1);
        for card in self.naming.get(&g).into_iter().flatten().filter_map(|c| self.cards.get(c)) {
            match card.slot {
                Some(s) if (rack.first..=last).contains(&s) => by_slot.entry(s).or_default().push(card),
                Some(s) => out.push(Check {
                    kind: Kind::SlotRange,
                    page: card.page,
                    at: None,
                    object: Object::Device(card.id),
                    said: Sentence::new("{card} has slot number {slot}; {rack} has slots {first}–{last}")
                        .with("card", Fill::own(card.tag.clone()))
                        .with("slot", s)
                        .with("rack", Fill::name(About::Device(rack.id), rack.tag.clone()))
                        .with("first", rack.first)
                        .with("last", last),
                    fix: self.slot_range_fix(rack, card),
                }),
                None => out.push(Check {
                    kind: Kind::SlotRange,
                    page: card.page,
                    at: None,
                    object: Object::Device(card.id),
                    said: Sentence::new("{card} is in {rack} but has no slot number")
                        .with("card", Fill::own(card.tag.clone()))
                        .with("rack", Fill::name(About::Device(rack.id), rack.tag.clone())),
                    fix: self.slot_range_fix(rack, card),
                }),
            }
        }
        if rack.cpu == rack.id {
            self.address_checks(doc, rack, &mut out);
        }
        let free = self.next_free(rack.id);
        for (s, mut cards) in by_slot {
            if cards.len() < 2 {
                continue;
            }
            cards.sort_by(|a, b| (a.tag.as_str(), a.id).cmp(&(b.tag.as_str(), b.id)));
            // By their own tags: one slot number is one name where the project names cards by their slot.
            let names: Vec<String> =
                cards.iter().map(|c| doc.devices().get(&c.id).and_then(ecad_model::Device::tag_shown).unwrap_or_else(|| c.tag.clone())).collect();
            for later in cards.iter().skip(1) {
                out.push(Check {
                    kind: Kind::SlotTwice,
                    page: later.page,
                    at: None,
                    object: Object::Device(later.id),
                    said: Sentence::new("{rack} slot {slot} is given to {cards}")
                        .with("rack", Fill::name(About::Device(rack.id), rack.tag.clone()))
                        .with("slot", s)
                        .with("cards", Fill::names(cards.iter().map(|c| About::Device(c.id)), names.join(", "))),
                    fix: free.map(|_| Fix::Plc(later.id, PlcFix::NextFreeSlot)),
                });
            }
        }
        out
    }

    /// Rows of one card: a channel drawn twice, beyond the count, or by a
    /// symbol for another kind of channel. None for a channel stated not used.
    fn channel_checks(&self, doc: &Document, card: &CardData, out: &mut Vec<Check>) {
        let first = channels::first_number(doc, card.id);
        let place = |rid: ecad_model::RepresentationId| -> String {
            let Some(r) = doc.representations().get(&rid) else { return "?".into() };
            let at = crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| pl.origin);
            at.and_then(|a| ecad_model::connectivity::wiring::place(doc, r.page, a))
                .map_or_else(|| crate::references::cables::page_number_words(doc, r.page), |p| p.text(doc.settings().reference_style()))
        };
        let mut highest: Option<u32> = None;
        for (i, ch) in card.chans.iter().filter(|(_, ch)| !ch.not_used) {
            if let Some(range) = ch.range.as_ref().filter(|_| card.has_flat_range(*i)) {
                out.push(Check {
                    kind: Kind::ChannelRange,
                    page: ch.cells.first().map(|(_, page, _)| *page).or(card.page),
                    at: None,
                    object: Object::Device(card.id),
                    said: Sentence::new("{card} channel {channel}: the minimum and maximum of {range} are the same")
                        .with("card", Fill::own(card.tag.clone()))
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
                    object: Object::Device(card.id),
                    said: Sentence::new("{card} channel {channel} is drawn twice ({places})")
                        .with("card", Fill::own(card.tag.clone()))
                        .with("channel", i + first)
                        .with("places", Fill::names(ch.cells.iter().map(|(r, _, _)| About::Symbol(*r)), places.join(", "))),
                    fix: Some(Fix::Plc(card.id, PlcFix::ChannelTwice(*i))),
                });
            }
            if *i >= card.channels {
                highest = Some(highest.map_or(*i, |h| h.max(*i)));
            }
            // How a temperature is wired is the person's choice; an input drawn as an output is not.
            let kind = card.signal(*i).map(Signal::kind);
            for (_, page, w) in &ch.cells {
                if let (Some(w), Some(kind)) = (w, kind)
                    && w.kind() != kind
                {
                    out.push(Check {
                        kind: Kind::ChannelType,
                        page: Some(*page),
                        at: None,
                        object: Object::Device(card.id),
                        said: Sentence::new("{card} channel {channel} is {noun}; it is drawn as {drawn}")
                            .with("card", Fill::own(card.tag.clone()))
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
                page: card.page,
                at: None,
                object: Object::Device(card.id),
                said: Sentence::new("{card} has channel {channel} drawn; it has {n} channels")
                    .with("card", Fill::own(card.tag.clone()))
                    .with("channel", h + first)
                    .with("n", card.channels),
                fix: (h < rack::MAX_CHANNELS).then_some(Fix::Plc(card.id, PlcFix::ChannelOver(h))),
            });
        }
    }

    /// Rows of the nodes of one CPU, the one of node `rack`: blocks that overlap or overflow, an address
    /// given twice.
    fn address_checks(&self, doc: &Document, rack: &RackData, out: &mut Vec<Check>) {
        let cards: Vec<&CardData> = self.nodes.get(&rack.id).into_iter().flatten().flat_map(|n| self.cards_of(*n)).collect();
        for card in &cards {
            if self.blocks.get(&card.id).is_some_and(|b| b.overflow) {
                out.push(Check {
                    kind: Kind::AddressOverflow,
                    page: card.page,
                    at: None,
                    object: Object::Device(card.id),
                    said: Sentence::new("{card}'s block passes byte {byte}")
                        .with("card", Fill::own(card.tag.clone()))
                        .with("byte", address::MAX_BYTE),
                    fix: Some(Fix::Plc(card.id, PlcFix::Unpin)),
                });
            }
        }
        for output in [false, true] {
            let spans: Vec<(&CardData, (u32, u32))> = cards
                .iter()
                .filter_map(|c| {
                    let b = self.blocks.get(&c.id)?;
                    Some((*c, if output { b.output? } else { b.input? }))
                })
                .collect();
            let free = spans.iter().map(|(_, (a, b))| a.saturating_add(*b)).max().unwrap_or(0);
            // The row goes on the later card in node and slot order, naming the first earlier one it overlaps. One that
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
                        said: Sentence::new("{later} {dir} {block} overlap {earlier} {dir} {earlier_block} ({rack})")
                            .with("later", Fill::own(later.tag.clone()))
                            .with("dir", dir)
                            .with("block", address::block_words(style, output, (*s, *n)))
                            .with("earlier", Fill::name(About::Device(e.id), e.tag.clone()))
                            .with("earlier_block", address::block_words(style, output, *span))
                            .with("rack", Fill::name(About::Device(rack.id), rack.tag.clone())),
                        fix: Some(Fix::Plc(later.id, PlcFix::Overlap { output, free })),
                    });
                }
            }
        }
        // An address given twice on this CPU (at least one of them typed).
        // One address however it is written: `%I2.0` and `I2.0`.
        let mut seen: BTreeMap<String, (String, Vec<(&CardData, u32, bool)>)> = BTreeMap::new();
        for card in &cards {
            let typed: BTreeSet<u32> = card.chans.iter().filter(|(_, ch)| ch.typed.is_some()).map(|(i, _)| *i).collect();
            for i in 0..card.channels.max(card.chans.keys().next_back().map_or(0, |x| x + 1)) {
                if card.is_not_used(i) {
                    continue;
                }
                let (a, t) = self.address_of(card.id, i);
                // A channel that goes both ways has an output address beside its input one.
                let both = card.signal(i).is_some_and(|s| s.direction() == Direction::Both);
                let second = if both { self.automatic(card.id, i, true).map(|a| (a, false)) } else { None };
                for (a, t) in a.map(|a| (a, t || typed.contains(&i))).into_iter().chain(second) {
                    seen.entry(addressing::same_address(&a)).or_insert_with(|| (a, Vec::new())).1.push((card, i, t));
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
                    if *t { Sentence::new("{card} channel {channel} (typed)") } else { Sentence::new("{card} channel {channel}") }
                        .with("card", Fill::name(About::Device(c.id), c.tag.clone()))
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

    /// The Checks rows about each node and slot.
    pub(crate) fn group_rows(&self) -> &BTreeMap<Group, Vec<Check>> {
        &self.checks
    }

    /// The Checks rows about them together: how many are in no node or have no address, and the names channels share.
    pub(crate) fn project_rows(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let n = self.unracked.len();
        if n > 0 {
            let said = if n == 1 { Sentence::new("1 PLC slot is in no node") } else { Sentence::new("{n} PLC slots are in no node").with("n", n) };
            out.push(Check {
                kind: Kind::Unracked,
                page: None,
                at: None,
                object: Object::None,
                said,
                fix: Some(Fix::Plc(DeviceId(0), PlcFix::Unracked)),
            });
        }
        out.extend(self.signal_checks());
        let n: usize = self.no_address.values().sum();
        if n > 0 {
            let said =
                if n == 1 { Sentence::new("1 used channel has no address") } else { Sentence::new("{n} used channels have no address").with("n", n) };
            out.push(Check {
                kind: Kind::NoAddress,
                page: None,
                at: None,
                object: Object::None,
                said,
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
        let mut by_plc: BTreeMap<Option<DeviceId>, BTreeMap<String, Vec<(&CardData, u32)>>> = BTreeMap::new();
        for card in self.cards.values().filter(|c| c.has_channels) {
            let plc = self.cpu_of(card);
            for (i, ch) in card.chans.iter().filter(|(_, ch)| !ch.not_used) {
                let Some(t) = &ch.tag else { continue };
                by_plc.entry(plc).or_default().entry(signals::name_key(t)).or_default().push((card, *i));
                if !format.name_ok(t) {
                    out.push(Check {
                        kind: Kind::PlcTagChars,
                        page: card.page,
                        at: None,
                        object: Object::Device(card.id),
                        said: Sentence::new("{card} channel {channel}").with("card", Fill::own(card.tag.clone())).with("channel", i + card.first),
                        fix: Some(Fix::Plc(card.id, PlcFix::Rename(*i))),
                    });
                }
            }
        }
        for tags in by_plc.values() {
            for holders in tags.values().filter(|h| h.len() > 1) {
                let words = |(c, i): &(&CardData, u32)| {
                    Sentence::new("{card} channel {channel}")
                        .with("card", Fill::name(About::Device(c.id), c.tag.clone()))
                        .with("channel", i + c.first)
                };
                for (k, h) in holders.iter().enumerate() {
                    let others: Vec<Sentence> = holders.iter().enumerate().filter(|(j, _)| *j != k).take(3).map(|(_, o)| words(o)).collect();
                    let tag = h.0.chans.get(&h.1).and_then(|x| x.tag.clone()).unwrap_or_default();
                    out.push(Check {
                        kind: Kind::PlcTagTwice,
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
    /// row's fix carries them. Empty when the row's card is gone.
    pub(crate) fn fix_commands(&self, c: DeviceId, fix: PlcFix) -> Vec<(String, &'static str, Value)> {
        let tag = self.tag_of(c);
        match fix {
            PlcFix::NextFreeSlot => {
                let Some(card) = self.cards.get(&c) else { return Vec::new() };
                let RackRef::Rack(r) = card.rack else { return Vec::new() };
                match self.next_free(r) {
                    Some(s) => vec![(format!("Move {tag} to slot {s}"), "plcslot", json!({"card": c.hex(), "slot": s}))],
                    None => Vec::new(),
                }
            }
            PlcFix::RackMissing => vec![
                (format!("Put {tag} in node…"), "plcslot", json!({"card": c.hex()})),
                ("Take out of node".to_string(), "plcslot", json!({"card": c.hex(), "rack": null})),
            ],
            PlcFix::SlotRange { .. } => {
                let Some(card) = self.cards.get(&c) else { return Vec::new() };
                let RackRef::Rack(r) = card.rack else { return Vec::new() };
                let Some(rack) = self.racks.get(&r) else { return Vec::new() };
                let mut out = Vec::new();
                if let Some(n) = Self::slots_to_reach(rack, card) {
                    out.push((
                        format!("Raise {} to {n} slots", rack.tag),
                        "setprop",
                        json!({"device": r.hex(), "key": crate::defaults::plc::SLOTS.key, "value": n.to_string()}),
                    ));
                }
                if let Some(s) = self.next_free(r) {
                    out.push((format!("Move to slot {s}"), "plcslot", json!({"card": c.hex(), "slot": s})));
                }
                out
            }
            PlcFix::ChannelTwice(i) => {
                let Some(card) = self.cards.get(&c) else { return Vec::new() };
                let free = (0..channels::MAX_INDEX).find(|j| !card.chans.get(j).is_some_and(|x| !x.points.is_empty())).unwrap_or(0);
                let (first, i_shown) = (self.first_of(c), i);
                vec![(
                    format!("Move to channel {}", free + first),
                    "plcchannel",
                    json!({"card": c.hex(), "channel": i_shown + first, "move_to": free + first}),
                )]
            }
            PlcFix::ChannelOver(h) => {
                let n = h.saturating_add(1);
                if n > rack::MAX_CHANNELS {
                    return Vec::new();
                }
                vec![(format!("Raise to {n} channels"), "setprop", json!({"device": c.hex(), "key": rack::CHANNELS_KEY, "value": n.to_string()}))]
            }
            PlcFix::Overlap { output, free } => {
                let start = if output { "output_start" } else { "input_start" };
                vec![
                    (format!("Move {tag} after the others (pin at byte {free})"), "plcaddress", json!({"card": c.hex(), start: free})),
                    (format!("Unpin {tag}"), "plcaddress", json!({"card": c.hex(), start: null})),
                ]
            }
            PlcFix::Unpin => vec![(format!("Unpin {tag}"), "plcaddress", json!({"card": c.hex(), "input_start": null, "output_start": null}))],
            PlcFix::ClearTyped(i) => {
                let first = self.first_of(c);
                vec![("Clear the typed address".to_string(), "plcchannel", json!({"card": c.hex(), "channel": i + first, "address": null}))]
            }
            PlcFix::NoAddress => self
                .racks_by_tag()
                .into_iter()
                .filter(|r| self.no_address.contains_key(&r.id))
                .map(|r| (format!("Set {}'s address style", r.tag), "plcaddress", json!({"rack": r.id.hex(), "style": "byte.bit"})))
                .collect(),
            PlcFix::Rename(_) => Vec::new(),
            PlcFix::Unracked => self
                .unracked_by_tag()
                .into_iter()
                .map(|c| (format!("Put {} in node…", self.tag_of(c)), "plcslot", json!({"card": c.hex()})))
                .collect(),
        }
    }

    /// The first channel number of card `c` as the model last read it.
    fn first_of(&self, c: DeviceId) -> u32 {
        self.cards.get(&c).map_or(0, |x| x.first)
    }

    /// How many sheets the I/O page needs at `per` lines a sheet, from the kept row counts (no rows
    /// made): the packing, [`sheets::io_pack`].
    pub fn iolist_sheets(&self, per: usize) -> usize {
        sheets::io_pack(self, per).len().max(1)
    }

    /// The Checks rows about device `c` (a card or a rack), from its own group, its rack's (slot rows sit there) and its
    /// CPU's (address rows).
    pub(crate) fn checks_naming(&self, c: DeviceId) -> impl Iterator<Item = &Check> {
        let rack = self.cards.get(&c).and_then(|x| match x.rack {
            RackRef::Rack(r) | RackRef::Missing(r) => Some(r),
            _ => None,
        });
        let own = self.checks.get(&c).into_iter().flatten();
        let cpu = self.racks.get(&rack.unwrap_or(c)).map(|r| r.cpu);
        let more = rack.filter(|r| *r != c).and_then(|r| self.checks.get(&r)).into_iter().flatten();
        let of_cpu = cpu.filter(|r| *r != c && Some(*r) != rack).and_then(|r| self.checks.get(&r)).into_iter().flatten();
        own.chain(more).chain(of_cpu).filter(move |k| overview::names(&k.object, c))
    }

    /// The racks by tag.
    pub fn racks_by_tag(&self) -> Vec<&RackData> {
        let mut v: Vec<&RackData> = self.racks.values().collect();
        v.sort_by(|a, b| (a.tag.as_str(), a.id).cmp(&(b.tag.as_str(), b.id)));
        v
    }

    /// The cards in no rack (or naming one that is missing), by tag.
    pub(crate) fn unracked_by_tag(&self) -> Vec<DeviceId> {
        let mut v: Vec<&CardData> = self.cards.values().filter(|c| !matches!(c.rack, RackRef::Rack(_))).collect();
        v.sort_by(|a, b| (a.tag.as_str(), a.id).cmp(&(b.tag.as_str(), b.id)));
        v.into_iter().map(|c| c.id).collect()
    }

    /// The cards of rack `r` in slot order (then tag).
    pub fn cards_of(&self, r: DeviceId) -> Vec<&CardData> {
        let mut v: Vec<&CardData> =
            self.naming.get(&r).into_iter().flatten().filter_map(|c| self.cards.get(c)).filter(|c| c.rack == RackRef::Rack(r)).collect();
        v.sort_by(|a, b| (a.slot, a.tag.as_str(), a.id).cmp(&(b.slot, b.tag.as_str(), b.id)));
        v
    }

    /// How many of node `r`'s places have a slot in them: each place once, whatever shares it, and nothing outside
    /// them. The head is in none of them.
    pub fn slot_count(&self, r: &RackData) -> crate::plc::SlotCount {
        let used: BTreeSet<u32> = self.cards_of(r.id).into_iter().filter_map(|c| c.slot).filter(|s| r.has_slot(*s)).collect();
        crate::plc::SlotCount { used: u32::try_from(used.len()).unwrap_or(u32::MAX), of: r.slots }
    }

    /// One card as `plcracks` lists it.
    pub(crate) fn card_plan(&self, doc: &Document, c: DeviceId) -> Option<CardPlan> {
        let card = self.cards.get(&c)?;
        let tile = overview::card_tile(doc, self, card, String::new());
        let (inputs, outputs) = overview::spans(self, card);
        let rack = match card.rack {
            RackRef::Rack(r) => Some(self.tag_of(r)),
            RackRef::Missing(_) => Some("missing".to_string()),
            RackRef::None => None,
        };
        let counts = card.counts();
        let span = |x: Option<(u32, u32)>| x.map(|(s, n)| [s, s.saturating_add(n).saturating_sub(1)]);
        let block = self.blocks.get(&c);
        Some(CardPlan {
            card: c,
            tag: card.tag.clone(),
            kind: card.type_code(),
            rack,
            slot: card.slot,
            channels: card.channels,
            used: counts.used,
            reserved: counts.reserved,
            spare: counts.spare,
            not_used: counts.not_used,
            kind_words: card.kind.english(),
            inputs: span(block.and_then(|b| b.input)),
            outputs: span(block.and_then(|b| b.output)),
            pinned: block.is_some_and(|b| !b.pinned.is_none()),
            manufacturer_part_no: card.manufacturer_part_no.clone(),
            manufacturer: card.manufacturer.clone(),
            pages: tile.pages.iter().map(|p| crate::references::cables::page_number(doc, *p)).collect(),
            checks: tile.checks,
            range: AddressRange { inputs, outputs },
        })
    }

    /// One rack as `plcracks` lists it: its slots in order, free ones too, then the cards outside its slots.
    pub(crate) fn rack_plan(&self, doc: &Document, r: &RackData) -> RackPlan {
        let cards = self.cards_of(r.id);
        let mut entries = Vec::new();
        for s in r.first..=r.last() {
            let here: Vec<&&CardData> = cards.iter().filter(|c| c.slot == Some(s)).collect();
            if here.is_empty() {
                entries.push(RackEntry::Free { slot: s });
            }
            entries.extend(here.into_iter().filter_map(|c| self.card_plan(doc, c.id)).map(|c| RackEntry::Card(Box::new(c))));
        }
        let outside = cards.iter().filter(|c| c.slot.is_none_or(|s| !r.has_slot(s)));
        entries.extend(outside.filter_map(|c| self.card_plan(doc, c.id)).map(|c| RackEntry::Outside(Box::new(c))));
        RackPlan {
            rack: r.id,
            tag: r.tag.clone(),
            body: r.ty.body().map(|b| ecad_model::Word::word(b).to_string()),
            kind: r.ty.code().to_string(),
            first: r.first,
            slots: r.slots,
            cards: entries,
        }
    }
}
