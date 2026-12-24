//! Addressing: live addresses by slot and channel, pinned starts, typed overrides,
//! and `plcaddress`.
//!
//! # Semantics
//! - Per rack, cards in slot order; one input and one output byte counter, starting at the rack's
//!   `plc.address.start.input` / `.output`. Each card takes a block (a card's
//!   `plc.addr.size` overrides its size); its block starts at its pinned `plc.addr.start` when set,
//!   else at the counter, and the counter then moves to the end of that block if that is further.
//! - Formats by the rack's `plc.address.style`: `byte.bit`, `iec`, `slot`, `none`.
//! - A typed `plc.ch.<i>.address` wins everywhere.
//! - Checked arithmetic: a block passing byte 65 535 has no address (`address-overflow`), never a
//!   panic.
//!
//! Every write (the commands, in ecad-engine's `cmd::plc`) is one transaction.

use std::collections::BTreeMap;

use ecad_model::{DeviceId, Document};

use crate::defaults::{self};
use crate::plc::rack::{self, CardType, Direction, RackRef};
use ecad_model::registry::Scope;

/// The `setprop` name of a module's pinned start byte.
pub(crate) const START_KEY: &str = "plc.addr.start";
/// The `setprop` name of a module's own block size in bytes.
pub(crate) const SIZE_KEY: &str = "plc.addr.size";
/// The highest byte an address may use.
pub const MAX_BYTE: u32 = ecad_model::objects::plc::MAX_BYTE;
/// The largest block size a card may set.
pub const MAX_SIZE: u32 = ecad_model::objects::plc::MAX_SIZE;

/// An address style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    ByteBit,
    Iec,
    /// `%I0.0`, `%Q2.2`, `%IW64`.
    Percent,
    Slot,
    None,
}

impl Style {
    /// Rack `r`'s style: the station's own, else the project's `plc.address.style`.
    pub fn of(doc: &Document, r: DeviceId) -> Style {
        if let Some(s) = crate::plc::edit::station_of(doc, r).and_then(|x| x.address_style) {
            return Style::of_stored(s);
        }
        Style::of_project(doc)
    }

    /// The project's style, for the nodes that set none.
    pub fn of_project(doc: &Document) -> Style {
        match ecad_model::registry::resolve(doc, &defaults::plc::ADDRESS_STYLE, Scope::project()).word() {
            "iec" => Style::Iec,
            "percent" => Style::Percent,
            "slot" => Style::Slot,
            "none" => Style::None,
            _ => Style::ByteBit,
        }
    }

    /// Card `c`'s style in rack `r`: the card's own, else the rack's ([`Style::of`]).
    pub fn of_card(doc: &Document, r: DeviceId, c: DeviceId) -> Style {
        match crate::plc::edit::module_of(doc, c).and_then(|m| m.address_style) {
            Some(s) => Style::of_stored(s),
            None => Style::of(doc, r),
        }
    }

    /// The style a station stores.
    pub fn of_stored(s: ecad_model::objects::plc::AddressStyle) -> Style {
        use ecad_model::objects::plc::AddressStyle as A;
        match s {
            A::ByteBit => Style::ByteBit,
            A::Iec => Style::Iec,
            A::Percent => Style::Percent,
            A::Slot => Style::Slot,
            A::None => Style::None,
        }
    }

    /// The style as a station stores it.
    pub fn stored(self) -> ecad_model::objects::plc::AddressStyle {
        use ecad_model::objects::plc::AddressStyle as A;
        match self {
            Style::ByteBit => A::ByteBit,
            Style::Iec => A::Iec,
            Style::Percent => A::Percent,
            Style::Slot => A::Slot,
            Style::None => A::None,
        }
    }

    /// The style a typed word names: `byte.bit`, `iec`, `percent`, `slot`, `none`.
    pub fn parse(word: &str) -> Option<Style> {
        [Style::ByteBit, Style::Iec, Style::Percent, Style::Slot, Style::None].into_iter().find(|s| s.word().eq_ignore_ascii_case(word.trim()))
    }

    pub fn word(self) -> &'static str {
        match self {
            Style::ByteBit => "byte.bit",
            Style::Iec => "iec",
            Style::Percent => "percent",
            Style::Slot => "slot",
            Style::None => "none",
        }
    }
}

/// An address style as a call names it (any case).
impl crate::commands::input::Words for Style {
    const WORDS: &'static [&'static str] = &["byte.bit", "iec", "percent", "slot", "none"];

    fn read(text: &str) -> Option<Style> {
        Style::parse(text)
    }
}

/// A card's pinned start, when set.
pub fn pinned(doc: &Document, c: DeviceId) -> Option<u32> {
    crate::plc::edit::module_of(doc, c).and_then(|m| m.address.start).filter(|n| *n <= MAX_BYTE)
}

/// The bytes one analogue or IO-Link channel of card `c` takes.
pub(crate) fn word_size(doc: &Document, c: DeviceId, ty: CardType) -> u32 {
    if let Some(n) = crate::plc::edit::module_of(doc, c).and_then(|m| m.channel_bytes) {
        return u32::from(n);
    }
    let e = if ty == CardType::Iol { &defaults::plc::IOL_BYTES } else { &defaults::plc::ANALOG_BYTES };
    let n = ecad_model::registry::resolve(doc, e, Scope::project()).number();
    if n.is_finite() && n >= 1.0 { (n as u32).min(32) } else { 2 }
}

/// Card `c`'s (input, output) block size in bytes for `n` channels.
pub fn sizes(doc: &Document, c: DeviceId, ty: CardType, n: u32) -> (u32, u32) {
    let own = crate::plc::edit::module_of(doc, c).and_then(|m| m.address.size).filter(|s| (1..=MAX_SIZE).contains(s));
    let digital = n.div_ceil(8);
    let word = word_size(doc, c, ty).saturating_mul(n);
    let (i, o) = match ty {
        CardType::Di => (digital, 0),
        CardType::Dq => (0, digital),
        CardType::Ai | CardType::Rtd => (word, 0),
        CardType::Ao => (0, word),
        CardType::Iol => (word, word),
        _ => (0, 0),
    };
    match own {
        Some(s) => (if i > 0 { s } else { 0 }, if o > 0 { s } else { 0 }),
        None => (i, o),
    }
}

/// A card's address block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Block {
    /// (start byte, size) of its inputs and outputs.
    pub input: Option<(u32, u32)>,
    pub output: Option<(u32, u32)>,
    pub pinned: bool,
    /// It would pass byte 65 535: no address.
    pub overflow: bool,
}

/// One card of a rack for the counters: (card, type, channel count, slot).
pub type Member = (DeviceId, CardType, u32, u32);

/// The blocks of a rack's cards, `members` in slot order.
pub fn blocks(doc: &Document, r: DeviceId, members: &[Member]) -> BTreeMap<DeviceId, Block> {
    let own = crate::plc::edit::station_of(doc, r).map(|s| s.start).unwrap_or_default();
    let start = |own: Option<u32>, e: &ecad_model::registry::Entry| {
        own.unwrap_or_else(|| {
            let n = ecad_model::registry::resolve(doc, e, Scope::project()).number();
            if n.is_finite() && n >= 0.0 { n as u32 } else { 0 }
        })
        .min(MAX_BYTE)
    };
    let (mut cin, mut cout) = (start(own.input, &defaults::plc::START_INPUT), start(own.output, &defaults::plc::START_OUTPUT));
    let mut out = BTreeMap::new();
    for (c, ty, n, _) in members {
        let (si, so) = sizes(doc, *c, *ty, *n);
        let pin = pinned(doc, *c);
        let mut b = Block { pinned: pin.is_some(), ..Block::default() };
        for (size, counter, slot) in [(si, &mut cin, &mut b.input), (so, &mut cout, &mut b.output)] {
            if size == 0 {
                continue;
            }
            let s = pin.unwrap_or(*counter);
            match s.checked_add(size).filter(|end| *end <= MAX_BYTE.saturating_add(1)) {
                Some(end) => {
                    *slot = Some((s, size));
                    *counter = (*counter).max(end);
                }
                None => b.overflow = true,
            }
        }
        if b.overflow {
            b.input = None;
            b.output = None;
        }
        out.insert(*c, b);
    }
    out
}

/// The automatic address of channel `i` of a card: `None` with style `none`, no
/// block, or past the block.
#[allow(clippy::too_many_arguments)]
pub fn automatic(style: Style, ty: CardType, block: &Block, slot: u32, i: u32, shown: u32, word: u32, output: bool) -> Option<String> {
    let (start, size) = if output { block.output? } else { block.input? };
    let (letter, iec) = if output { ('Q', "%Q") } else { ('I', "%I") };
    let digital = matches!(ty, CardType::Di | CardType::Dq);
    match style {
        Style::None => None,
        Style::Slot => Some(format!("{}:{slot}/{shown:02}", if output { 'O' } else { 'I' })),
        Style::ByteBit | Style::Iec | Style::Percent if digital => {
            let byte = start.checked_add(i / 8)?;
            if byte >= start.saturating_add(size) {
                return None;
            }
            let bit = i % 8;
            Some(match style {
                Style::Iec => format!("{iec}X{byte}.{bit}"),
                Style::Percent => format!("{iec}{byte}.{bit}"),
                _ => format!("{letter}{byte}.{bit}"),
            })
        }
        Style::ByteBit | Style::Iec | Style::Percent => {
            let byte = start.checked_add(i.checked_mul(word)?)?;
            if byte.checked_add(word)? > start.saturating_add(size) {
                return None;
            }
            Some(if matches!(style, Style::Iec | Style::Percent) { format!("{iec}W{byte}") } else { format!("{letter}W{byte}") })
        }
    }
}

/// `I2–I3`: a block in words.
pub fn block_words(style: Style, output: bool, (start, size): (u32, u32)) -> String {
    let letter = match (style, output) {
        (Style::Iec | Style::Percent, false) => "%I",
        (Style::Iec | Style::Percent, true) => "%Q",
        (_, false) => "I",
        (_, true) => "Q",
    };
    let end = start.saturating_add(size).saturating_sub(1);
    if end == start { format!("{letter}{start}") } else { format!("{letter}{start}–{letter}{end}") }
}

/// The address of channel `i` of card `c` as shown: the typed one (`typed: true`), else the
/// automatic input address (an output card's output address).
pub fn shown(doc: &Document, c: DeviceId, i: u32, auto: Option<String>) -> (Option<String>, bool) {
    let typed = crate::plc::edit::module_of(doc, c).and_then(|m| m.channel(i)).and_then(|x| x.address.as_ref()).map(ToString::to_string);
    match typed {
        Some(t) => (Some(t), true),
        None => (auto, false),
    }
}

/// The members of rack `r` read straight from the document (texts and commands, which have no
/// kept model): its cards with a slot, in slot order.
pub(crate) fn members_of(doc: &Document, r: DeviceId) -> Vec<Member> {
    let Some(station) = crate::plc::edit::station_of(doc, r) else { return Vec::new() };
    station
        .modules(doc, r)
        .into_iter()
        .filter_map(|(c, s)| {
            let ty = crate::plc::card_type_of(doc, c)?;
            (!ty.is_rack()).then_some((c, ty, rack::channel_count(doc, c), s?))
        })
        .collect()
}

/// What has a PLC address: a module's block is its own method, so the
/// Checks, the I/O list and the overview read it rather than work it out again.
pub trait Addressed {
    /// Module `id`'s address block in its station; `None` when it is in no station's slot.
    fn address_block(&self, doc: &Document, id: DeviceId) -> Option<Block>;
}

impl Addressed for ecad_model::objects::plc::PlcModule {
    fn address_block(&self, doc: &Document, id: DeviceId) -> Option<Block> {
        let r = self.rack.filter(|r| crate::plc::edit::station_of(doc, *r).is_some())?;
        self.slot?;
        blocks(doc, r, &members_of(doc, r)).get(&id).copied()
    }
}

/// A station's own reads: its modules, from the index's station → modules map.
pub trait Station {
    /// Station `id`'s modules with their slots, by slot then tag.
    fn modules(&self, doc: &Document, id: DeviceId) -> Vec<(DeviceId, Option<u32>)>;
    /// How many input and output channels its modules have.
    fn io_count(&self, doc: &Document, id: DeviceId) -> (u32, u32);
}

impl Station for ecad_model::objects::plc::PlcRack {
    fn modules(&self, doc: &Document, id: DeviceId) -> Vec<(DeviceId, Option<u32>)> {
        rack::cards_naming(doc, id)
    }

    fn io_count(&self, doc: &Document, id: DeviceId) -> (u32, u32) {
        let mut io = (0u32, 0u32);
        for (c, _) in self.modules(doc, id) {
            let (Some(ty), n) = (crate::plc::card_type_of(doc, c), rack::channel_count(doc, c)) else { continue };
            match ty.direction() {
                Direction::Input => io.0 = io.0.saturating_add(n),
                Direction::Output => io.1 = io.1.saturating_add(n),
                Direction::Both => {
                    io.0 = io.0.saturating_add(n);
                    io.1 = io.1.saturating_add(n);
                }
                Direction::None => {}
            }
        }
        io
    }
}

/// The direction of channel addresses a card shows first: its input, else its output.
pub fn shows_output(ty: CardType) -> bool {
    ty.direction() == Direction::Output
}

/// Card `c`'s automatic address of channel `i` (input; and output for IO-Link), worked out from the
/// document (texts, commands).
pub(crate) fn of_channel(
    doc: &Document, c: DeviceId, i: u32, kept: Option<&crate::plc::kept::Plc>, cache: &mut BTreeMap<DeviceId, BTreeMap<DeviceId, Block>>,
) -> (Option<String>, Option<String>) {
    let (RackRef::Rack(r), Some(slot)) = (rack::rack_ref(doc, c), rack::slot_of(doc, c)) else { return (None, None) };
    let Some(ty) = crate::plc::card_type_of(doc, c) else { return (None, None) };
    // The kept model's blocks when there is one; a walk otherwise, once per rack.
    let b = match kept {
        Some(p) => p.blocks.get(&c).copied(),
        None => cache.entry(r).or_insert_with(|| blocks(doc, r, &members_of(doc, r))).get(&c).copied(),
    };
    let Some(b) = b else { return (None, None) };
    let b = &b;
    let style = Style::of_card(doc, r, c);
    let shown_no = i.saturating_add(crate::plc::channels::first_number(doc, c));
    let word = word_size(doc, c, ty);
    let main = automatic(style, ty, b, slot, i, shown_no, word, shows_output(ty));
    let second = (ty == CardType::Iol).then(|| automatic(style, ty, b, slot, i, shown_no, word, true)).flatten();
    (main, second)
}

/// A snapshot of every card's block in `r` (for counting what a change moves).
pub fn snapshot(doc: &Document, r: DeviceId) -> BTreeMap<DeviceId, Block> {
    blocks(doc, r, &members_of(doc, r))
}
