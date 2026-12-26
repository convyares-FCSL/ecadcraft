//! The node overview: one [`Tile`] per slot of a node, shared
//! by Lists ▸ PLC (screen m of the UI spec) and the generated `plcnodes` sheet.
//!
//! # Semantics
//! - [`node_tiles`]: the node tile first, then one tile per slot from the node's first slot to the
//!   highest occupied one (gaps as free tiles), then one free tile for the next free slot unless the
//!   node is full. Never one tile per slot of a 999-slot node.
//! - [`no_node_tiles`]: one tile per slot in no node, by tag.
//! - Everything is read from the kept [`Plc`] model and the document; nothing is stored.
//!
//! Excludes: drawing. Lists ▸ PLC draws the tiles in `ecad-app`; the sheet in
//! [`crate::pages::generated`] (via `sheet_parts`).

use ecad_model::objects::plc::{ChannelKind, Signal};
use ecad_model::{DeviceId, Document, PageId, Subject};

use crate::checks::{Fix, Object, Sentence};
use crate::language::{Language, Prints};
use crate::plc::node::{NodeRef, SlotKind};
use crate::plc::{ChannelCounts, ChannelState, NodeData, PlcFix, SlotData, kept::Plc};

/// Most tiles one node shows (the free tile included): a node is at most [`crate::plc::node::MAX_SLOT`]
/// slots, but a node tile per slot of a hostile `plc.slots 999` with one slot at 999 is still
/// bounded here.
pub const MAX_TILES: usize = 1_001;

/// What the place of a node's head is called, on screen, on the page and in the CSV.
pub const HEAD: &str = "Head";

/// One channel square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Square {
    /// What the channel counts as.
    pub state: ChannelState,
    /// A Checks row names this channel: shown on screen, not printed.
    pub check: bool,
}

impl Square {
    /// The word of the legend and of a hover.
    pub fn words(self) -> &'static str {
        if self.check { "has a check" } else { self.state.word() }
    }
}

/// What a tile stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileKind {
    /// The node itself (its body).
    Node(DeviceId),
    /// A slot in a node (or in no node).
    Slot(DeviceId),
    /// A free slot.
    Free,
}

/// One tile.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub kind: TileKind,
    /// Its PLC type; none for a free slot.
    pub ty: Option<SlotKind>,
    /// That type as a person reads it, one of their own by its name.
    pub type_name: String,
    /// Its slot (none for the node tile and a slot in no node).
    pub slot_number: Option<u32>,
    /// `Slot 2`, [`HEAD`], `No node`.
    pub head: String,
    /// The tag, or `Free`.
    pub tag: String,
    /// `DQ 16`, or the slot's description; the node's type.
    pub what: String,
    /// `Q0.0–Q1.7`; `—` without addresses; the node's `32 slots, 6 used`.
    pub range: String,
    /// One per channel, in channel order.
    pub squares: Vec<Square>,
    /// Its channels counted (a check on one does not change what it counts as).
    pub counts: ChannelCounts,
    /// The pages it is drawn on, in book order.
    pub pages: Vec<PageId>,
    /// Its checks.
    pub checks: usize,
    /// Where its first drawing is, in the project's reference style (`108-B-2`).
    pub place: Option<String>,
    /// That drawing's page and point.
    pub go: Option<(PageId, ecad_model::Pt)>,
    /// Drawn: a slot with channels has a channel cell on a page; any other tile has a drawing.
    pub drawn: bool,
    /// The kind words at line 1's right (`16 outputs, relay`),
    /// and line 3: the slot's description, else its type name (`Output slot`).
    pub kind_words: String,
    /// The kind words in the language shown.
    pub kind_said: Sentence,
    pub title: String,
}

impl Tile {
    /// `9 of 16 used`; empty for a tile with no channels.
    pub fn used_words(&self) -> Sentence {
        match self.counts.total() {
            0 => Sentence::none(),
            n => Sentence::new("{used} of {n} used").with("used", self.counts.used).with("n", n),
        }
    }

    /// The tile as `lang` prints it: ECAD's words translated, a tag and a description as they were typed.
    pub fn printed(self, plc: &Plc, lang: Language) -> Tile {
        let described = match self.kind {
            TileKind::Node(r) => plc.nodes.get(&r).is_some_and(|r| r.description.is_some()),
            TileKind::Slot(c) => plc.slots.get(&c).is_some_and(|c| c.description.is_some() || c.ty == SlotKind::Custom),
            TileKind::Free => false,
        };
        let range = match self.kind {
            TileKind::Node(r) => plc.nodes.get(&r).map(|r| lang.said(&plc.slot_count(r).words())),
            _ => None,
        };
        Tile {
            head: self.slot_number.map_or_else(|| lang.say(&self.head).to_string(), |s| lang.said(&slot_number_words(s))),
            tag: if self.kind == TileKind::Free { lang.say(&self.tag).to_string() } else { self.tag },
            range: range.unwrap_or(self.range),
            kind_words: lang.said(&self.kind_said),
            title: if described { self.title } else { lang.say(&self.title).to_string() },
            ..self
        }
    }
}

impl Tile {
    /// The element name's part for this tile: `node`, the slot, `free.<slot>`,
    /// `norack.<tag>`.
    pub fn element(&self) -> String {
        match (self.kind, self.slot_number) {
            (TileKind::Node(_), _) => "node".into(),
            (TileKind::Free, Some(s)) => format!("free.{s}"),
            (TileKind::Free, None) => "free".into(),
            (TileKind::Slot(_), Some(s)) => s.to_string(),
            (TileKind::Slot(_), None) => format!("norack.{}", self.tag),
        }
    }

    /// The slot it shows, if any.
    pub fn slot(&self) -> Option<DeviceId> {
        match self.kind {
            TileKind::Slot(c) => Some(c),
            _ => None,
        }
    }
}

/// The pages `c` is drawn on, in book order.
pub fn pages_of(doc: &Document, c: DeviceId) -> Vec<PageId> {
    let pages: std::collections::BTreeSet<PageId> = doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page).collect();
    if pages.is_empty() {
        return Vec::new();
    }
    doc.page_order().iter().filter(|p| pages.contains(p)).copied().collect()
}

/// The place of `c`'s first drawing in book order (its body or a cell), as `108-B-2`, and its page and point.
pub(crate) fn first_place(doc: &Document, c: DeviceId) -> (Option<String>, Option<(PageId, ecad_model::Pt)>) {
    let first = pages_of(doc, c).into_iter().next();
    let Some(r) = first.and_then(|p| doc.representations_of(Subject::Device(c)).map(|(_, r)| r).find(|r| r.page == p)) else {
        return (None, None);
    };
    let (place, at) = crate::plc::iolist::rep_place(doc, r);
    (place, at.map(|at| (r.page, at)))
}

/// Where `c` is first drawn on `page` (a symbol's origin), for a go-to.
pub fn at_on(doc: &Document, c: DeviceId, page: PageId) -> Option<ecad_model::Pt> {
    doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.page == page).find_map(|(_, r)| {
        crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| pl.origin).or_else(|| r.connection_points.values().next().copied())
    })
}

/// Slot `slot`'s Checks rows, and the channels they name (`ChannelTwice`, `ChannelOver`,
/// `ClearTyped` carry the channel's index), with those whose range spans nothing.
pub fn checks_of(plc: &Plc, slot: DeviceId) -> (usize, Vec<u32>) {
    let mut n = 0;
    let mut chans: Vec<u32> = plc.slots.get(&slot).map(|x| x.chans.keys().copied().filter(|i| x.has_flat_range(*i)).collect()).unwrap_or_default();
    for c in plc.checks_naming(slot) {
        n += 1;
        if let Some(Fix::Plc(_, PlcFix::ChannelTwice(i) | PlcFix::ChannelOver(i) | PlcFix::ClearTyped(i))) = &c.fix {
            chans.push(*i);
        }
    }
    (n, chans)
}

/// The square of each channel `0..channels` of `slot`.
pub(crate) fn squares_of(slot: &SlotData, checked: &[u32]) -> Vec<Square> {
    (0..slot.channels).map(|i| Square { state: slot.state(i), check: checked.contains(&i) }).collect()
}

/// The slot's address spans (inputs, outputs) as `I0.0–I1.7`, each `None` when it has none.
pub fn spans(plc: &Plc, slot: &SlotData) -> (Option<String>, Option<String>) {
    // The first and the last of its channels that go that way.
    let span = |output: bool| -> Option<String> {
        let goes = |i: &u32| slot.signal(*i).is_some_and(|s| if output { s.direction().sets() } else { s.direction().reads() });
        let a = plc.automatic(slot.id, (0..slot.channels).find(goes)?, output)?;
        let b = plc.automatic(slot.id, (0..slot.channels).rfind(goes)?, output)?;
        Some(if a == b { a } else { format!("{a}\u{2013}{b}") })
    };
    (span(false), span(true))
}

/// `I0.0–I1.7` (inputs, then outputs: `IW12–IW18 / QW0–QW6`); `—` when the slot has no
/// automatic addresses.
pub(crate) fn range_words(plc: &Plc, slot: &SlotData) -> String {
    match spans(plc, slot) {
        (Some(i), Some(o)) => format!("{i} / {o}"),
        (Some(x), None) | (None, Some(x)) => x,
        (None, None) => "\u{2014}".into(),
    }
}

/// The kind words of slot `c`, of type `ty`: `16 inputs, 24 V`, `16 outputs, relay`, `4 analogue in, 4..20 mA`,
/// `4 DI, 2 DQ, 2 AI`, `CPU`, `power`, `comms, PROFINET, 2 ports`. A slot with channels says how many of each kind, and
/// their signal when they all carry one; a type of its own is said before them.
pub(crate) fn kind_sentence(doc: &Document, c: DeviceId, ty: SlotKind) -> Sentence {
    let base = match ty {
        SlotKind::Cpu => Some(Sentence::new("CPU")),
        SlotKind::Im => Some(Sentence::new("bus coupler")),
        SlotKind::Ps | SlotKind::Pm => Some(Sentence::new("power")),
        SlotKind::Cm => Some(Sentence::new("comms")),
        SlotKind::Drive => Some(Sentence::new("drive")),
        SlotKind::SafetyLogic => Some(Sentence::new("safety logic")),
        SlotKind::PotentialDistribution => Some(Sentence::new("potential distribution")),
        SlotKind::Fusing => Some(Sentence::new("fusing")),
        SlotKind::EndCap => Some(Sentence::new("end cap")),
        SlotKind::Shield => Some(Sentence::new("shield")),
        SlotKind::Custom => Some(Sentence::new("{subject}").with("subject", crate::plc::node::type_name_of(doc, c, ty))),
        SlotKind::Di | SlotKind::Dq | SlotKind::Ai | SlotKind::Ao | SlotKind::Mixed | SlotKind::Iol | SlotKind::Position | SlotKind::Measurement => {
            None
        }
    };
    let Some(m) = crate::plc::edit::slot_of(doc, c) else { return base.unwrap_or_else(|| Sentence::new("slot")) };
    if let (Some(base), ecad_model::objects::plc::PlcType::Communication(link)) = (&base, &m.plc_type) {
        let with = |t| Sentence::new(t).with("base", base.clone()).with("protocol", link.protocol.label().to_string());
        return match link.ports.len() {
            0 => with("{base}, {protocol}"),
            1 => with("{base}, {protocol}, 1 port"),
            n => with("{base}, {protocol}, {n} ports").with("n", n),
        };
    }
    let signals = || (0..m.channel_count()).filter_map(|i| m.signal_of(i));
    let mut counts = crate::plc::signals::kind_counts(signals());
    let carried: std::collections::BTreeSet<&Signal> = signals().collect();
    if counts.is_empty() {
        counts.extend(ty.first_signal().map(|s| (s.kind(), 0)));
    }
    let mut parts: Vec<Sentence> = base.into_iter().collect();
    if counts.len() > 1 {
        // Several kinds by their codes: in words they are longer than a tile.
        parts.push(Sentence::new("{subject}").with("subject", crate::plc::signals::counts_words(&counts)));
    } else {
        parts.extend(counts.into_iter().map(|(k, n)| channels_sentence(k, n)));
    }
    // An IO-Link port says so by its kind already.
    if carried.len() == 1
        && let Some(only) = carried.first()
        && only.kind() != ChannelKind::IoLink
    {
        parts.push(Sentence::new("{subject}").with("subject", only.label().to_string()));
    }
    match parts.len() {
        0 => Sentence::new("slot"),
        1 => parts.pop().unwrap_or_else(Sentence::none),
        _ => Sentence::new("{subject}").with("subject", crate::checks::Fill::Saids(parts)),
    }
}

/// `16 inputs`: how many channels of `kind`.
fn channels_sentence(kind: ChannelKind, n: u32) -> Sentence {
    Sentence::new(match (kind, n) {
        (ChannelKind::DigitalIn, 1) => "{n} input",
        (ChannelKind::DigitalIn, _) => "{n} inputs",
        (ChannelKind::DigitalOut, 1) => "{n} output",
        (ChannelKind::DigitalOut, _) => "{n} outputs",
        (ChannelKind::AnalogIn, _) => "{n} analogue in",
        (ChannelKind::AnalogOut, _) => "{n} analogue out",
        (ChannelKind::IoLink, _) => "{n} IO-Link",
        (ChannelKind::Position, _) => "{n} position",
        (ChannelKind::Measurement, _) => "{n} measurement",
    })
    .with("n", n)
}

/// The slot's type name (when it has no description): `Output slot`.
pub fn type_name(t: SlotKind) -> &'static str {
    match t {
        SlotKind::Cpu => "CPU",
        SlotKind::Im => "Bus coupler",
        SlotKind::Di => "Digital inputs",
        SlotKind::Dq => "Digital outputs",
        SlotKind::Ai => "Analogue inputs",
        SlotKind::Ao => "Analogue outputs",
        SlotKind::Mixed => "Mixed channels",
        SlotKind::Iol => "IO-Link ports",
        SlotKind::Ps => "Power supply",
        SlotKind::Pm => "Power feed",
        SlotKind::Cm => "Communication",
        SlotKind::Position => "Position",
        SlotKind::Drive => "Drive",
        SlotKind::Measurement => "Measurement",
        SlotKind::SafetyLogic => "Safety logic",
        SlotKind::PotentialDistribution => "Potential distribution",
        SlotKind::Fusing => "Fusing",
        SlotKind::EndCap => "End cap",
        SlotKind::Shield => "Shield",
        SlotKind::Custom => "Other type",
    }
}

/// Node head or slot `c`'s own description (not the name of a built-in slot body, which a placement writes), if any.
pub(crate) fn description(doc: &Document, c: DeviceId) -> Option<String> {
    use crate::symbols::{StarterKey, catalogue::starter};
    let is_body = |v: &str| SlotKind::ALL.into_iter().filter_map(SlotKind::body).chain([StarterKey::Plcrtd]).any(|k| starter(k).name == v);
    doc.devices().get(&c).and_then(|x| x.description.as_ref()).map(|v| v.as_str()).filter(|v| !v.is_empty() && !is_body(v)).map(str::to_string)
}

/// `DQ 16`, or the slot's description when it has one.
pub(crate) fn what_words(slot: &SlotData) -> String {
    match &slot.description {
        Some(d) => d.clone(),
        None => slot.summary(),
    }
}

/// The tile of slot `slot` at its number.
pub fn slot_tile(doc: &Document, plc: &Plc, slot: &SlotData, head: String) -> Tile {
    let (checks, checked) = checks_of(plc, slot.id);
    let (place, go) = first_place(doc, slot.id);
    Tile {
        kind: TileKind::Slot(slot.id),
        ty: Some(slot.ty),
        type_name: slot.type_name.clone(),
        slot_number: slot.slot_number.filter(|_| matches!(slot.node, NodeRef::Node(_))),
        head,
        tag: slot.tag.clone(),
        what: what_words(slot),
        range: if slot.has_channels { range_words(plc, slot) } else { String::new() },
        squares: if slot.has_channels { squares_of(slot, &checked) } else { Vec::new() },
        counts: slot.counts(),
        pages: pages_of(doc, slot.id),
        checks,
        place,
        go,
        drawn: if slot.has_channels { slot.chans.values().any(|c| !c.cells.is_empty()) } else { !pages_of(doc, slot.id).is_empty() },
        kind_words: slot.kind.english(),
        kind_said: slot.kind.clone(),
        title: slot.description.clone().unwrap_or_else(|| match slot.ty {
            SlotKind::Custom => slot.type_name.clone(),
            // A slot stated to be of one kind that has others too is not named for that one.
            ty if ty.first_signal().is_some() && slot.is_mixed() => type_name(SlotKind::Mixed).to_string(),
            ty => type_name(ty).to_string(),
        }),
    }
}

/// `Slot 2`.
pub(crate) fn slot_number_words(slot_number: u32) -> Sentence {
    Sentence::new("Slot {slot_number}").with("slot_number", slot_number)
}

/// A free tile for `slot_number`.
fn free_tile(slot_number: u32) -> Tile {
    Tile {
        kind: TileKind::Free,
        ty: None,
        type_name: String::new(),
        slot_number: Some(slot_number),
        head: format!("Slot {slot_number}"),
        tag: "Free".into(),
        what: String::new(),
        range: String::new(),
        squares: Vec::new(),
        counts: ChannelCounts::default(),
        pages: Vec::new(),
        checks: 0,
        place: None,
        go: None,
        drawn: false,
        kind_words: String::new(),
        kind_said: Sentence::none(),
        title: String::new(),
    }
}

/// The tiles after a node's own, as (head, slot number, slot): slots from the first to the highest
/// occupied (gaps free), the next free slot unless the node is full, then slots outside the range
/// or in no slot. At most [`MAX_TILES`] − 1.
pub fn layout(plc: &Plc, node: &NodeData) -> Vec<(String, Option<u32>, Option<DeviceId>)> {
    let mut out = Vec::new();
    let slots = plc.slots_of(node.id);
    let last = node.last();
    let in_range = |c: &&&SlotData| c.slot_number.is_some_and(|s| node.has_slot(s));
    let highest = slots.iter().filter(in_range).filter_map(|c| c.slot_number).max();
    let cap = MAX_TILES - 1;
    if let Some(h) = highest {
        // `slots` is in slot order: one walk.
        let mut it = slots.iter().filter(in_range).peekable();
        for s in node.first..=h {
            if out.len() >= cap {
                break;
            }
            let mut any = false;
            while let Some(c) = it.next_if(|c| c.slot_number == Some(s)) {
                any = true;
                out.push((format!("Slot {s}"), Some(s), Some(c.id)));
            }
            if !any {
                out.push((format!("Slot {s}"), Some(s), None));
            }
        }
    }
    let next = highest.map_or(Some(node.first), |h| h.checked_add(1).filter(|n| *n <= last));
    if let Some(n) = next
        && out.len() < cap
    {
        out.push((format!("Slot {n}"), Some(n), None));
    }
    for c in slots.iter().filter(|c| !in_range(c)) {
        if out.len() >= cap {
            break;
        }
        let head = c.slot_number.map_or_else(|| "No slot".to_string(), |s| format!("Slot {s}"));
        out.push((head, None, Some(c.id)));
    }
    out
}

/// How many tiles node `node` shows (its own included), without making them.
pub(crate) fn tile_count(plc: &Plc, node: &NodeData) -> usize {
    1 + layout(plc, node).len()
}

/// The tiles of node `node` (module docs).
pub fn node_tiles(doc: &Document, plc: &Plc, node: &NodeData) -> Vec<Tile> {
    let (place, go) = first_place(doc, node.id);
    let mut out = vec![Tile {
        kind: TileKind::Node(node.id),
        ty: Some(node.ty),
        type_name: node.ty.shown().to_string(),
        slot_number: None,
        head: HEAD.into(),
        tag: node.tag.clone(),
        what: node.ty.shown().to_string(),
        range: plc.slot_count(node).words().english(),
        squares: Vec::new(),
        counts: ChannelCounts::default(),
        pages: pages_of(doc, node.id),
        checks: plc.checks_naming(node.id).count(),
        place,
        go,
        drawn: !pages_of(doc, node.id).is_empty(),
        kind_words: if node.ty == SlotKind::Cpu { "CPU".into() } else { "bus coupler".into() },
        kind_said: Sentence::new(if node.ty == SlotKind::Cpu { "CPU" } else { "bus coupler" }),
        title: node.description.clone().unwrap_or_else(|| type_name(node.ty).to_string()),
    }];
    for (head, slot_number, slot) in layout(plc, node) {
        match slot.and_then(|c| plc.slots.get(&c)) {
            Some(c) => out.push(slot_tile(doc, plc, c, head)),
            None => out.push(free_tile(slot_number.unwrap_or(node.first))),
        }
    }
    out
}

/// The tiles of the slots in no node (or naming a missing one), by tag.
pub fn no_node_tiles(doc: &Document, plc: &Plc) -> Vec<Tile> {
    plc.no_node_by_tag().into_iter().filter_map(|c| plc.slots.get(&c)).take(MAX_TILES).map(|c| slot_tile(doc, plc, c, "No node".into())).collect()
}

/// One choice of Lists ▸ PLC's node chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chip {
    Node(DeviceId, String),
    /// The slots in no node, and how many.
    NoNode(usize),
}

impl Chip {
    /// `-N01 CPU`, `No node 2`.
    pub fn words(&self) -> String {
        match self {
            Chip::Node(_, w) => w.clone(),
            Chip::NoNode(n) => format!("No node {n}"),
        }
    }

    /// The element name's part: the node's tag, or `none`.
    pub fn element(&self, plc: &Plc) -> String {
        match self {
            Chip::Node(r, _) => format!("ecad.plc.node.{}", plc.nodes.get(r).map_or("?", |x| x.tag.as_str())),
            Chip::NoNode(_) => "ecad.plc.node.none".into(),
        }
    }
}

/// What the slots of a node draw from its backplane and what its head supplies to it, in mA.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Backplane {
    pub supplied: Option<f64>,
    /// The sum of the currents known.
    pub draw: f64,
    /// How many slots do not say what they draw: the sum is then at least [`Backplane::draw`].
    pub unknown: usize,
}

impl Backplane {
    pub fn of(doc: &Document, plc: &Plc, node: DeviceId) -> Backplane {
        let mut b = Backplane { supplied: super::edit::node_of(doc, node).and_then(|s| s.backplane_budget).map(|a| a.0), ..Backplane::default() };
        for c in plc.slots_of(node) {
            match super::edit::slot_of(doc, c.id).and_then(|m| m.backplane_current) {
                Some(a) => b.draw += a.0,
                None => b.unknown += 1,
            }
        }
        b
    }

    /// `at least 220 mA of 300 mA`; nothing when neither side says anything.
    pub fn said(&self) -> Option<Sentence> {
        if self.supplied.is_none() && self.draw <= 0.0 {
            return None;
        }
        let ma = |v: f64| ecad_model::geometry::units::number_text(v, "");
        let said = match (self.supplied, self.unknown > 0) {
            (Some(_), false) => Sentence::new("{draw} mA of {supplied} mA"),
            (Some(_), true) => Sentence::new("at least {draw} mA of {supplied} mA"),
            (None, false) => Sentence::new("{draw} mA; supplied not set"),
            (None, true) => Sentence::new("at least {draw} mA; supplied not set"),
        }
        .with("draw", ma(self.draw));
        Some(match self.supplied {
            Some(s) => said.with("supplied", ma(s)),
            None => said,
        })
    }
}

/// The node chips: one per node by tag, then `No node n` when slots are in no node.
pub fn chips(plc: &Plc) -> Vec<Chip> {
    let mut out: Vec<Chip> = plc.nodes_by_tag().into_iter().map(|r| Chip::Node(r.id, format!("{} {}", r.tag, r.ty.shown()))).collect();
    let n = plc.no_node_by_tag().len();
    if n > 0 {
        out.push(Chip::NoNode(n));
    }
    out
}

/// The tiles of a chip.
pub fn chip_tiles(doc: &Document, plc: &Plc, chip: &Chip) -> Vec<Tile> {
    match chip {
        Chip::Node(r, _) => plc.nodes.get(r).map(|node| node_tiles(doc, plc, node)).unwrap_or_default(),
        Chip::NoNode(_) => no_node_tiles(doc, plc),
    }
}

/// The channels of a chip's slots, counted, without making its tiles.
pub fn chip_counts(plc: &Plc, chip: &Chip) -> ChannelCounts {
    match chip {
        Chip::Node(r, _) => plc.slots_of(*r).into_iter().map(SlotData::counts).sum(),
        Chip::NoNode(_) => plc.no_node_by_tag().into_iter().filter_map(|c| plc.slots.get(&c)).map(SlotData::counts).sum(),
    }
}

/// Whether a Checks row is about `c`.
pub(crate) fn names(o: &Object, c: DeviceId) -> bool {
    *o == Object::Device(c)
}
