//! Addressing: live addresses by slot and channel, pinned starts, typed overrides,
//! and `plcaddress`.
//!
//! # Semantics
//! - Per node, slots in slot order; one input and one output byte counter, starting at the node's
//!   `plc.address.start.input` / `.output`. Each slot takes a block (a slot's
//!   `plc.addr.size` overrides its size); its inputs start at its pinned `plc.addr.start.input` when set, its outputs at
//!   `plc.addr.start.output`, else at the counter (the next even byte for a slot with values of two bytes or more), and the counter then moves to the end of that block if that is further.
//! - Formats by the node's `plc.address.style`: `byte.bit`, `iec`, `slot`, `none`.
//! - A value's letter is its width: `B` one byte, `W` two, `D` four; one of any other width is written by its first
//!   byte (`IB12`).
//! - A typed `plc.ch.<i>.address` wins everywhere.
//! - Checked arithmetic: a block passing byte 65 535 has no address (`address-overflow`), never a
//!   panic.
//!
//! Every write (the commands, in ecad-engine's `cmd::plc`) is one transaction.

use std::collections::BTreeMap;

use ecad_model::{DeviceId, Document};

use crate::defaults::{self};
use crate::plc::node::{self, NodeRef};
use ecad_model::objects::plc::{ChannelGroup, ChannelKind, Direction, IoStart, PlcSlot, Signal};
use ecad_model::registry::Scope;

/// The `setprop` names of the first byte a slot's inputs and its outputs are pinned at.
pub(crate) const START_INPUT_KEY: &str = "plc.addr.start.input";
pub(crate) const START_OUTPUT_KEY: &str = "plc.addr.start.output";
/// The `setprop` name of a slot's own block size in bytes.
pub(crate) const SIZE_KEY: &str = "plc.addr.size";
/// The highest byte an address may use.
pub const MAX_BYTE: u32 = ecad_model::objects::plc::MAX_BYTE;
/// The largest block size a slot may set.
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
    /// Node `r`'s style: the node's own, else the project's `plc.address.style`.
    pub fn of(doc: &Document, r: DeviceId) -> Style {
        if let Some(s) = crate::plc::edit::node_of(doc, r).and_then(|x| x.address_style) {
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

    /// Slot `c`'s style in node `r`: the slot's own, else the node's ([`Style::of`]).
    pub fn of_slot(doc: &Document, r: DeviceId, c: DeviceId) -> Style {
        match crate::plc::edit::slot_of(doc, c).and_then(|m| m.address_style) {
            Some(s) => Style::of_stored(s),
            None => Style::of(doc, r),
        }
    }

    /// The style a node stores.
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

    /// The style as a node stores it.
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

/// Where slot `c`'s inputs and outputs are pinned, each when set.
pub fn pinned(doc: &Document, c: DeviceId) -> IoStart {
    let start = crate::plc::edit::slot_of(doc, c).map(|m| m.address.start).unwrap_or_default();
    IoStart { input: start.input.filter(|n| *n <= MAX_BYTE), output: start.output.filter(|n| *n <= MAX_BYTE) }
}

/// The bytes one channel that is not a bit takes: an IO-Link port, and any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelBytes {
    pub port: u32,
    pub other: u32,
}

impl ChannelBytes {
    /// Slot `c`'s: its own, else the project's.
    pub(crate) fn of(doc: &Document, c: DeviceId) -> ChannelBytes {
        if let Some(n) = crate::plc::edit::slot_of(doc, c).and_then(|m| m.channel_bytes).map(u32::from) {
            return ChannelBytes { port: n, other: n };
        }
        let project = |e: &ecad_model::registry::Entry| {
            let n = ecad_model::registry::resolve(doc, e, Scope::project()).number();
            if n.is_finite() && n >= 1.0 { (n as u32).min(32) } else { 2 }
        };
        ChannelBytes { port: project(&defaults::plc::IOL_BYTES), other: project(&defaults::plc::ANALOG_BYTES) }
    }

    fn for_kind(self, kind: ChannelKind) -> u32 {
        if kind == ChannelKind::IoLink { self.port } else { self.other }
    }
}

/// Where a channel is in its slot's block of one direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A bit, counted from the block's first.
    Bit(u32),
    /// `size` bytes from the block's byte `at`.
    Bytes { at: u32, size: u32 },
}

/// One channel's place among its slot's inputs and among its outputs, `None` in the direction it does not go.
pub type Places = (Option<Place>, Option<Place>);

/// Where the channels of one group are in their slot's block of one direction.
#[derive(Debug, Clone, Copy, Default)]
struct Area {
    /// The bit of its first channel.
    bit: u32,
    /// The byte of its first value, and from one value to the next.
    value: u32,
    stride: u32,
}

/// Whether a channel of `signal` is among the slot's outputs, or its inputs.
fn goes(signal: &Signal, output: bool) -> bool {
    if output { signal.direction().sets() } else { signal.direction().reads() }
}

/// How many values of its area channel `x` of group `g` comes after: its own number where the group's channels are
/// values, else the channels before it that are.
fn value_at(g: &ChannelGroup, x: u16, output: bool) -> u32 {
    if !g.signal.kind().is_digital() {
        return u32::from(x);
    }
    let values = g.channels.range(..x).filter_map(|(_, c)| c.signal.as_ref()).filter(|s| !s.kind().is_digital() && goes(s, output));
    u32::try_from(values.count()).unwrap_or(u32::MAX)
}

/// `at`, or the next even byte: where a value of two bytes or more (`wide`) starts.
fn even(at: u32, wide: bool) -> u32 {
    if wide { at.saturating_add(at % 2) } else { at }
}

/// One direction of a slot: the area of each of its channel groups, and what they take together.
#[derive(Debug, Clone, Default)]
struct Side {
    areas: Vec<Area>,
    size: u32,
    /// It holds a value of two bytes or more, which starts on an even byte.
    wide: bool,
}

impl Side {
    /// The channels of slot `m` that go `output` or not. Its bits come first, group after group, each from the bit
    /// after the last: a group of outputs has no input bits, so inputs and outputs each start at bit 0. A channel keeps
    /// its number in its group, so in a group of several kinds the bit follows its place. The values
    /// come after the bits, in the order of the channels.
    fn of(m: &PlcSlot, bytes: ChannelBytes, output: bool) -> Side {
        let mut bits = 0u32;
        let mut areas = Vec::with_capacity(m.groups.len());
        for g in &m.groups {
            let n = u32::from(g.count);
            let mut signals: Vec<&Signal> = g.channels.iter().filter(|(x, _)| **x < g.count).filter_map(|(_, c)| c.signal.as_ref()).collect();
            // The group's own signal, unless every channel of it says another.
            if u32::try_from(signals.len()).unwrap_or(u32::MAX) < n {
                signals.push(&g.signal);
            }
            signals.retain(|s| goes(s, output));
            let stride = signals.iter().filter(|s| !s.kind().is_digital()).map(|s| bytes.for_kind(s.kind())).max().unwrap_or(0);
            areas.push(Area { bit: bits, value: 0, stride });
            if signals.iter().any(|s| s.kind().is_digital()) {
                bits = bits.saturating_add(n);
            }
        }
        let wide = areas.iter().any(|a| a.stride >= 2);
        let mut end = even(bits.div_ceil(8), wide);
        for (a, g) in areas.iter_mut().zip(&m.groups) {
            a.value = end;
            end = end.saturating_add(a.stride.saturating_mul(value_at(g, g.count, output)));
        }
        Side { areas, size: end, wide }
    }
}

/// Where a slot's channels are in its blocks, worked out once for all of them.
#[derive(Debug, Clone)]
pub struct Layout<'a> {
    data: &'a PlcSlot,
    bytes: ChannelBytes,
    input: Side,
    output: Side,
}

impl<'a> Layout<'a> {
    pub fn new(data: &'a PlcSlot, bytes: ChannelBytes) -> Layout<'a> {
        Layout { data, bytes, input: Side::of(data, bytes, false), output: Side::of(data, bytes, true) }
    }

    /// Where channel `i` is among the slot's inputs and outputs.
    pub fn places(&self, i: u32) -> Places {
        let (Some((g, x)), Some(signal)) = (self.data.locate(i), self.data.signal_of(i)) else { return (None, None) };
        let kind = signal.kind();
        let at = |side: &Side, output: bool| {
            let a = side.areas.get(g).copied()?;
            Some(if kind.is_digital() {
                Place::Bit(a.bit.saturating_add(u32::from(x)))
            } else {
                let size = self.bytes.for_kind(kind);
                let before = self.data.groups.get(g).map_or(0, |g| value_at(g, x, output));
                Place::Bytes { at: a.value.saturating_add(a.stride.max(size).saturating_mul(before)), size }
            })
        };
        let d = signal.direction();
        (if d.reads() { at(&self.input, false) } else { None }, if d.sets() { at(&self.output, true) } else { None })
    }
}

/// Slot `c`'s (input, output) block size in bytes, and whether each holds a value of two bytes or more.
fn sizes(doc: &Document, c: DeviceId) -> [(u32, bool); 2] {
    let Some(m) = crate::plc::edit::slot_of(doc, c) else { return Default::default() };
    let own = m.address.size.filter(|s| (1..=MAX_SIZE).contains(s));
    let bytes = ChannelBytes::of(doc, c);
    [false, true].map(|output| {
        let side = Side::of(m, bytes, output);
        (if side.size == 0 { 0 } else { own.unwrap_or(side.size) }, side.wide)
    })
}

/// A slot's address block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Block {
    /// (start byte, size) of its inputs and outputs.
    pub input: Option<(u32, u32)>,
    pub output: Option<(u32, u32)>,
    /// Where each is pinned, when it is.
    pub pinned: IoStart,
    /// It would pass byte 65 535: no address.
    pub overflow: bool,
}

/// One slot of a node for the counters: (slot, slot number).
pub type Member = (DeviceId, u32);

/// The first input and output byte a node counts from when it is the first of its CPU and has none of its own.
fn project_starts(doc: &Document) -> (u32, u32) {
    let start = |e: &ecad_model::registry::Entry| {
        let n = ecad_model::registry::resolve(doc, e, Scope::project()).number();
        if n.is_finite() && n >= 0.0 { (n as u32).min(MAX_BYTE) } else { 0 }
    };
    (start(&defaults::plc::START_INPUT), start(&defaults::plc::START_OUTPUT))
}

/// The blocks of every slot of the CPU of node `cpu`, node after node ([`node::nodes_of`]). A node with a start of its
/// own counts from there; any other goes on after the last byte of those before it.
pub fn blocks(doc: &Document, cpu: DeviceId) -> BTreeMap<DeviceId, Block> {
    let mut next = project_starts(doc);
    let mut out = BTreeMap::new();
    for node in node::nodes_of(doc, cpu) {
        let own = crate::plc::edit::node_of(doc, node).map(|s| s.start).unwrap_or_default();
        let from = (own.input.unwrap_or(next.0).min(MAX_BYTE), own.output.unwrap_or(next.1).min(MAX_BYTE));
        let end = node_blocks(doc, &members_of(doc, node), from, &mut out);
        next = (next.0.max(end.0), next.1.max(end.1));
    }
    out
}

/// The blocks of one node's slots, `members` in slot order, counted from the input and output byte `from`: put in
/// `out`, and the bytes after them.
fn node_blocks(doc: &Document, members: &[Member], from: (u32, u32), out: &mut BTreeMap<DeviceId, Block>) -> (u32, u32) {
    let (mut cin, mut cout) = from;
    for (c, _) in members {
        let [(si, wi), (so, wo)] = sizes(doc, *c);
        let pin = pinned(doc, *c);
        let mut b = Block { pinned: pin, ..Block::default() };
        for (size, wide, pin, counter, slot_number) in [(si, wi, pin.input, &mut cin, &mut b.input), (so, wo, pin.output, &mut cout, &mut b.output)] {
            if size == 0 {
                continue;
            }
            let s = pin.unwrap_or(even(*counter, wide));
            match s.checked_add(size).filter(|end| *end <= MAX_BYTE.saturating_add(1)) {
                Some(end) => {
                    *slot_number = Some((s, size));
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
    (cin, cout)
}

/// The automatic address of the channel numbered `shown` at `place` in `block`, in slot `slot`: `None` with style
/// `none`, no block, or past the block.
pub fn automatic(style: Style, block: &Block, slot_number: u32, place: Place, shown: u32, output: bool) -> Option<String> {
    let (start, size) = if output { block.output? } else { block.input? };
    let (letter, iec) = if output { ('Q', "%Q") } else { ('I', "%I") };
    match (style, place) {
        (Style::None, _) => None,
        (Style::Slot, _) => Some(format!("{}:{slot_number}/{shown:02}", if output { 'O' } else { 'I' })),
        (Style::ByteBit | Style::Iec | Style::Percent, Place::Bit(i)) => {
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
        (Style::ByteBit | Style::Iec | Style::Percent, Place::Bytes { at, size: word }) => {
            let byte = start.checked_add(at)?;
            if byte.checked_add(word)? > start.saturating_add(size) {
                return None;
            }
            let width = width_letter(word);
            Some(if matches!(style, Style::Iec | Style::Percent) { format!("{iec}{width}{byte}") } else { format!("{letter}{width}{byte}") })
        }
    }
}

/// The letter of a value of `bytes` bytes. One of a width that has no letter is written by its first byte.
fn width_letter(bytes: u32) -> char {
    match bytes {
        2 => 'W',
        4 => 'D',
        _ => 'B',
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

/// The address of channel `i` of slot `c` as shown: the typed one (`typed: true`), else the
/// automatic input address (an output slot's output address).
pub fn shown(doc: &Document, c: DeviceId, i: u32, auto: Option<String>) -> (Option<String>, bool) {
    let typed = crate::plc::edit::slot_of(doc, c).and_then(|m| m.channel(i)).and_then(|x| x.address.as_ref()).map(ToString::to_string);
    match typed {
        Some(t) => (Some(t), true),
        None => (auto, false),
    }
}

/// The members of node `r` read straight from the document (texts and commands, which have no
/// kept model): its slots with a slot, in slot order.
pub(crate) fn members_of(doc: &Document, r: DeviceId) -> Vec<Member> {
    let Some(node) = crate::plc::edit::node_of(doc, r) else { return Vec::new() };
    node.slots(doc, r)
        .into_iter()
        .filter_map(|(c, s)| {
            crate::plc::edit::slot_of(doc, c)?;
            Some((c, s?))
        })
        .collect()
}

/// What has a PLC address: a slot's block is its own method, so the
/// Checks, the I/O list and the overview read it rather than work it out again.
pub trait Addressed {
    /// Slot `id`'s address block among those of its node's CPU; `None` when it is in no node's slot.
    fn address_block(&self, doc: &Document, id: DeviceId) -> Option<Block>;
}

impl Addressed for ecad_model::objects::plc::PlcSlot {
    fn address_block(&self, doc: &Document, id: DeviceId) -> Option<Block> {
        let r = self.node.filter(|r| crate::plc::edit::node_of(doc, *r).is_some())?;
        self.slot_number?;
        blocks(doc, node::cpu_of(doc, r)).get(&id).copied()
    }
}

/// A node's own reads: its slots, from the index's node → slots map.
pub trait Node {
    /// Node `id`'s slots with their slots, by slot number, then tag.
    fn slots(&self, doc: &Document, id: DeviceId) -> Vec<(DeviceId, Option<u32>)>;
    /// How many input and output channels its slots have.
    fn io_count(&self, doc: &Document, id: DeviceId) -> (u32, u32);
}

impl Node for ecad_model::objects::plc::PlcNode {
    fn slots(&self, doc: &Document, id: DeviceId) -> Vec<(DeviceId, Option<u32>)> {
        node::slots_naming(doc, id)
    }

    fn io_count(&self, doc: &Document, id: DeviceId) -> (u32, u32) {
        let mut io = (0u32, 0u32);
        for (c, _) in self.slots(doc, id) {
            let Some(m) = crate::plc::edit::slot_of(doc, c) else { continue };
            for d in (0..m.channel_count()).filter_map(|i| m.signal_of(i)).map(Signal::direction) {
                io.0 = io.0.saturating_add(u32::from(d.reads()));
                io.1 = io.1.saturating_add(u32::from(d.sets()));
            }
        }
        io
    }
}

/// Whether the address a channel shows first is its output's: only one the PLC does not read.
pub fn shows_output(signal: &Signal) -> bool {
    signal.direction() == Direction::Output
}

/// Slot `c`'s automatic address of channel `i` (input; and output for IO-Link), worked out from the document. `kept` is the kept
/// PLC view where there is one; `cache` holds the blocks of each node met so far: hand the same one to every call on one document.
pub fn of_channel(
    doc: &Document, c: DeviceId, i: u32, kept: Option<&crate::plc::kept::Plc>, cache: &mut BTreeMap<DeviceId, BTreeMap<DeviceId, Block>>,
) -> (Option<String>, Option<String>) {
    let (NodeRef::Node(r), Some(slot_number)) = (node::node_ref(doc, c), node::slot_number_of(doc, c)) else { return (None, None) };
    let Some(m) = crate::plc::edit::slot_of(doc, c) else { return (None, None) };
    // The kept model's blocks when there is one; a walk otherwise, once per CPU.
    let b = match kept {
        Some(p) => p.blocks.get(&c).copied(),
        None => {
            let cpu = node::cpu_of(doc, r);
            cache.entry(cpu).or_insert_with(|| blocks(doc, cpu)).get(&c).copied()
        }
    };
    let Some(b) = b else { return (None, None) };
    let b = &b;
    let style = Style::of_slot(doc, r, c);
    let shown_no = i.saturating_add(crate::plc::channels::first_number(doc, c));
    let (input, output) = Layout::new(m, ChannelBytes::of(doc, c)).places(i);
    let address = |p: Option<Place>, out: bool| automatic(style, b, slot_number, p?, shown_no, out);
    match input {
        Some(_) => (address(input, false), address(output, true)),
        None => (address(output, true), None),
    }
}

/// A snapshot of the block of every slot of node `r`'s CPU (for counting what a change moves).
pub fn snapshot(doc: &Document, r: DeviceId) -> BTreeMap<DeviceId, Block> {
    blocks(doc, node::cpu_of(doc, r))
}

/// An address read from a tag table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// An I/O address, normalised.
    Io(String),
    /// Not an I/O address (memory, data block, timer, empty).
    NotIo,
    /// Shaped like an I/O address, but not one (`Q2.9`, `Q-1.0`, a byte past the end).
    Bad,
}

/// Normalise an address.
pub fn normalise(raw: &str) -> Address {
    let mut s: String = raw.chars().filter(|c| !c.is_whitespace() && *c != '%').collect::<String>().to_ascii_uppercase();
    if s.is_empty() || s.len() > 32 {
        return if s.is_empty() { Address::NotIo } else { Address::Bad };
    }
    if let Some(x) = s.strip_suffix(":P") {
        s = x.to_string();
    }
    // Periphery prefix and German mnemonics.
    let (dir, rest) = if let Some(r) = s.strip_prefix("PE").or_else(|| s.strip_prefix("PI")) {
        ('I', r)
    } else if let Some(r) = s.strip_prefix("PA").or_else(|| s.strip_prefix("PQ")) {
        ('Q', r)
    } else if let Some(r) = s.strip_prefix('I').or_else(|| s.strip_prefix('E')) {
        ('I', r)
    } else if let Some(r) = s.strip_prefix('Q').or_else(|| s.strip_prefix('A')) {
        ('Q', r)
    } else {
        return Address::NotIo;
    };
    // The size letter: X (bit, dropped), B, W, D; nothing is a bit address.
    let (size, num) = match rest.chars().next() {
        Some('X') => ("", rest.get(1..).unwrap_or_default()),
        Some(c @ ('B' | 'W' | 'D')) => (
            if c == 'B' {
                "B"
            } else if c == 'W' {
                "W"
            } else {
                "D"
            },
            rest.get(1..).unwrap_or_default(),
        ),
        Some(c) if c.is_ascii_digit() => ("", rest),
        // A sign after the direction: shaped like I/O, but no address.
        Some('-' | '+') => return Address::Bad,
        // `AB…`, `IN…`, anything else after I/Q/E/A: not an I/O address.
        _ => return Address::NotIo,
    };
    let digits = |t: &str| t.len() <= 6 && ecad_model::naming::words::is_digits(t);
    let max = crate::plc::address::MAX_BYTE;
    if size.is_empty() {
        let Some((byte, bit)) = num.split_once('.') else { return Address::Bad };
        if !digits(byte) || bit.len() != 1 || !digits(bit) {
            return Address::Bad;
        }
        let (Ok(b), Ok(t)) = (byte.parse::<u32>(), bit.parse::<u32>()) else { return Address::Bad };
        if b > max || t > 7 {
            return Address::Bad;
        }
        return Address::Io(format!("{dir}{b}.{t}"));
    }
    if !digits(num) {
        return Address::Bad;
    }
    match num.parse::<u32>() {
        Ok(b) if b <= max => Address::Io(format!("{dir}{size}{b}")),
        _ => Address::Bad,
    }
}

/// The normalised form of an ECAD address (any address style but `slot` and `none`), if it is I/O.
pub fn key_of(address: &str) -> Option<String> {
    match normalise(address) {
        Address::Io(a) => Some(a),
        _ => None,
    }
}
