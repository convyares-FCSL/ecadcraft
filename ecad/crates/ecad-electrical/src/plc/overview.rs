//! The rack overview: one [`Tile`] per slot of a rack, shared
//! by Lists ▸ PLC (screen m of the UI spec) and the generated `plcrack` sheet.
//!
//! # Semantics
//! - [`rack_tiles`]: the rack tile first, then one tile per slot from the rack's first slot to the
//!   highest occupied one (gaps as free tiles), then one free tile for the next free slot unless the
//!   rack is full. Never one tile per slot of a 999-slot rack.
//! - [`unracked_tiles`]: one tile per card in no rack, by tag.
//! - Everything is read from the kept [`Plc`] model and the document; nothing is stored.
//!
//! Excludes: drawing. Lists ▸ PLC draws the tiles in `ecad-app`; the sheet in
//! [`crate::pages::generated`] (via `sheet_parts`).

use ecad_model::objects::plc::{ChannelKind, Signal};
use ecad_model::{DeviceId, Document, PageId, Subject};

use crate::checks::{Fix, Object, Sentence};
use crate::language::{Language, Prints};
use crate::plc::rack::{CardType, RackRef};
use crate::plc::{CardData, ChannelCounts, ChannelState, PlcFix, RackData, kept::Plc};

/// Most tiles one rack shows (the free tile included): a rack is at most [`crate::plc::rack::MAX_SLOT`]
/// slots, but a rack tile per slot of a hostile `plc.slots 999` with one card in slot 999 is still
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
    /// The rack itself (its body).
    Rack(DeviceId),
    /// A card in a slot (or in no rack).
    Card(DeviceId),
    /// A free slot.
    Free,
}

/// One tile.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub kind: TileKind,
    /// Its PLC type; none for a free slot.
    pub ty: Option<CardType>,
    /// That type as a person reads it, one of their own by its name.
    pub type_name: String,
    /// Its slot (none for the rack tile and a card in no rack).
    pub slot: Option<u32>,
    /// `Slot 2`, [`HEAD`], `No rack`.
    pub head: String,
    /// The tag, or `Free`.
    pub tag: String,
    /// `DQ 16`, or the card's description; the rack's type.
    pub what: String,
    /// `Q0.0–Q1.7`; `—` without addresses; the rack's `32 slots, 6 used`.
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
    /// Drawn: a card with channels has a channel cell on a page; any other tile has a drawing.
    pub drawn: bool,
    /// The kind words at line 1's right (`16 outputs, relay`),
    /// and line 3: the card's description, else its type name (`Output card`).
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
            TileKind::Rack(r) => plc.racks.get(&r).is_some_and(|r| r.description.is_some()),
            TileKind::Card(c) => plc.cards.get(&c).is_some_and(|c| c.description.is_some() || c.ty == CardType::Custom),
            TileKind::Free => false,
        };
        let range = match self.kind {
            TileKind::Rack(r) => plc.racks.get(&r).map(|r| lang.said(&plc.slot_count(r).words())),
            _ => None,
        };
        Tile {
            head: self.slot.map_or_else(|| lang.say(&self.head).to_string(), |s| lang.said(&slot_words(s))),
            tag: if self.kind == TileKind::Free { lang.say(&self.tag).to_string() } else { self.tag },
            range: range.unwrap_or(self.range),
            kind_words: lang.said(&self.kind_said),
            title: if described { self.title } else { lang.say(&self.title).to_string() },
            ..self
        }
    }
}

impl Tile {
    /// The element name's part for this tile: `rack`, the slot, `free.<slot>`,
    /// `norack.<tag>`.
    pub fn element(&self) -> String {
        match (self.kind, self.slot) {
            (TileKind::Rack(_), _) => "rack".into(),
            (TileKind::Free, Some(s)) => format!("free.{s}"),
            (TileKind::Free, None) => "free".into(),
            (TileKind::Card(_), Some(s)) => s.to_string(),
            (TileKind::Card(_), None) => format!("norack.{}", self.tag),
        }
    }

    /// The card it shows, if any.
    pub fn card(&self) -> Option<DeviceId> {
        match self.kind {
            TileKind::Card(c) => Some(c),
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

/// The place of `c`'s first drawing in book order (its body or a cell), as `108-B-2`.
pub(crate) fn first_place(doc: &Document, c: DeviceId) -> Option<String> {
    let first = pages_of(doc, c).into_iter().next()?;
    let r = doc.representations_of(Subject::Device(c)).map(|(_, r)| r).find(|r| r.page == first)?;
    crate::plc::iolist::rep_place(doc, r).0
}

/// Where `c` is first drawn on `page` (a symbol's origin), for a go-to.
pub fn at_on(doc: &Document, c: DeviceId, page: PageId) -> Option<ecad_model::Pt> {
    doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.page == page).find_map(|(_, r)| {
        crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| pl.origin).or_else(|| r.connection_points.values().next().copied())
    })
}

/// Card `card`'s Checks rows, and the channels they name (`ChannelTwice`, `ChannelOver`,
/// `ClearTyped` carry the channel's index), with those whose range spans nothing.
pub fn checks_of(plc: &Plc, card: DeviceId) -> (usize, Vec<u32>) {
    let mut n = 0;
    let mut chans: Vec<u32> = plc.cards.get(&card).map(|x| x.chans.keys().copied().filter(|i| x.has_flat_range(*i)).collect()).unwrap_or_default();
    for c in plc.checks_naming(card) {
        n += 1;
        if let Some(Fix::Plc(_, PlcFix::ChannelTwice(i) | PlcFix::ChannelOver(i) | PlcFix::ClearTyped(i))) = &c.fix {
            chans.push(*i);
        }
    }
    (n, chans)
}

/// The square of each channel `0..channels` of `card`.
pub(crate) fn squares_of(card: &CardData, checked: &[u32]) -> Vec<Square> {
    (0..card.channels).map(|i| Square { state: card.state(i), check: checked.contains(&i) }).collect()
}

/// The card's address spans (inputs, outputs) as `I0.0–I1.7`, each `None` when it has none.
pub fn spans(plc: &Plc, card: &CardData) -> (Option<String>, Option<String>) {
    // The first and the last of its channels that go that way.
    let span = |output: bool| -> Option<String> {
        let goes = |i: &u32| card.signal(*i).is_some_and(|s| if output { s.direction().sets() } else { s.direction().reads() });
        let a = plc.automatic(card.id, (0..card.channels).find(goes)?, output)?;
        let b = plc.automatic(card.id, (0..card.channels).rfind(goes)?, output)?;
        Some(if a == b { a } else { format!("{a}\u{2013}{b}") })
    };
    (span(false), span(true))
}

/// `I0.0–I1.7` (inputs, then outputs: `IW12–IW18 / QW0–QW6`); `—` when the card has no
/// automatic addresses.
pub(crate) fn range_words(plc: &Plc, card: &CardData) -> String {
    match spans(plc, card) {
        (Some(i), Some(o)) => format!("{i} / {o}"),
        (Some(x), None) | (None, Some(x)) => x,
        (None, None) => "\u{2014}".into(),
    }
}

/// The kind words of slot `c`, of type `ty`: `16 inputs, 24 V`, `16 outputs, relay`, `4 analogue in, 4..20 mA`,
/// `4 DI, 2 DQ, 2 AI`, `CPU`, `power`, `comms, PROFINET, 2 ports`. A slot with channels says how many of each kind, and
/// their signal when they all carry one; a type of its own is said before them.
pub(crate) fn kind_sentence(doc: &Document, c: DeviceId, ty: CardType) -> Sentence {
    let base = match ty {
        CardType::Cpu => Some(Sentence::new("CPU")),
        CardType::Im => Some(Sentence::new("bus coupler")),
        CardType::Ps | CardType::Pm => Some(Sentence::new("power")),
        CardType::Cm => Some(Sentence::new("comms")),
        CardType::Drive => Some(Sentence::new("drive")),
        CardType::SafetyLogic => Some(Sentence::new("safety logic")),
        CardType::PotentialDistribution => Some(Sentence::new("potential distribution")),
        CardType::Fusing => Some(Sentence::new("fusing")),
        CardType::EndCap => Some(Sentence::new("end cap")),
        CardType::Shield => Some(Sentence::new("shield")),
        CardType::Custom => Some(Sentence::new("{subject}").with("subject", crate::plc::rack::type_name_of(doc, c, ty))),
        CardType::Di | CardType::Dq | CardType::Ai | CardType::Ao | CardType::Mixed | CardType::Iol | CardType::Position | CardType::Measurement => {
            None
        }
    };
    let Some(m) = crate::plc::edit::module_of(doc, c) else { return base.unwrap_or_else(|| Sentence::new("slot")) };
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

/// The card's type name (when it has no description): `Output card`.
pub fn type_name(t: CardType) -> &'static str {
    match t {
        CardType::Cpu => "CPU",
        CardType::Im => "Bus coupler",
        CardType::Di => "Digital inputs",
        CardType::Dq => "Digital outputs",
        CardType::Ai => "Analogue inputs",
        CardType::Ao => "Analogue outputs",
        CardType::Mixed => "Mixed channels",
        CardType::Iol => "IO-Link ports",
        CardType::Ps => "Power supply",
        CardType::Pm => "Power feed",
        CardType::Cm => "Communication",
        CardType::Position => "Position",
        CardType::Drive => "Drive",
        CardType::Measurement => "Measurement",
        CardType::SafetyLogic => "Safety logic",
        CardType::PotentialDistribution => "Potential distribution",
        CardType::Fusing => "Fusing",
        CardType::EndCap => "End cap",
        CardType::Shield => "Shield",
        CardType::Custom => "Other type",
    }
}

/// Node head or slot `c`'s own description (not the name of a built-in slot body, which a placement writes), if any.
pub(crate) fn description(doc: &Document, c: DeviceId) -> Option<String> {
    use crate::symbols::{StarterKey, catalogue::starter};
    let is_body = |v: &str| CardType::ALL.into_iter().filter_map(CardType::body).chain([StarterKey::Plcrtd]).any(|k| starter(k).name == v);
    doc.devices().get(&c).and_then(|x| x.description.as_ref()).map(|v| v.as_str()).filter(|v| !v.is_empty() && !is_body(v)).map(str::to_string)
}

/// `DQ 16`, or the card's description when it has one.
pub(crate) fn what_words(card: &CardData) -> String {
    match &card.description {
        Some(d) => d.clone(),
        None => card.summary(),
    }
}

/// The tile of card `card` in `slot`.
pub fn card_tile(doc: &Document, plc: &Plc, card: &CardData, head: String) -> Tile {
    let (checks, checked) = checks_of(plc, card.id);
    Tile {
        kind: TileKind::Card(card.id),
        ty: Some(card.ty),
        type_name: card.type_name.clone(),
        slot: card.slot.filter(|_| matches!(card.rack, RackRef::Rack(_))),
        head,
        tag: card.tag.clone(),
        what: what_words(card),
        range: if card.has_channels { range_words(plc, card) } else { String::new() },
        squares: if card.has_channels { squares_of(card, &checked) } else { Vec::new() },
        counts: card.counts(),
        pages: pages_of(doc, card.id),
        checks,
        place: first_place(doc, card.id),
        drawn: if card.has_channels { card.chans.values().any(|c| !c.cells.is_empty()) } else { !pages_of(doc, card.id).is_empty() },
        kind_words: card.kind.english(),
        kind_said: card.kind.clone(),
        title: card.description.clone().unwrap_or_else(|| match card.ty {
            CardType::Custom => card.type_name.clone(),
            // A slot stated to be of one kind that has others too is not named for that one.
            ty if ty.first_signal().is_some() && card.is_mixed() => type_name(CardType::Mixed).to_string(),
            ty => type_name(ty).to_string(),
        }),
    }
}

/// `Slot 2`.
pub(crate) fn slot_words(slot: u32) -> Sentence {
    Sentence::new("Slot {slot}").with("slot", slot)
}

/// A free tile for `slot`.
fn free_tile(slot: u32) -> Tile {
    Tile {
        kind: TileKind::Free,
        ty: None,
        type_name: String::new(),
        slot: Some(slot),
        head: format!("Slot {slot}"),
        tag: "Free".into(),
        what: String::new(),
        range: String::new(),
        squares: Vec::new(),
        counts: ChannelCounts::default(),
        pages: Vec::new(),
        checks: 0,
        place: None,
        drawn: false,
        kind_words: String::new(),
        kind_said: Sentence::none(),
        title: String::new(),
    }
}

/// The tiles after a rack's own, as (head, slot, card): slots from the first to the highest
/// occupied (gaps free), the next free slot unless the rack is full, then cards outside the range
/// or in no slot. At most [`MAX_TILES`] − 1.
pub fn layout(plc: &Plc, rack: &RackData) -> Vec<(String, Option<u32>, Option<DeviceId>)> {
    let mut out = Vec::new();
    let cards = plc.cards_of(rack.id);
    let last = rack.last();
    let in_range = |c: &&&CardData| c.slot.is_some_and(|s| rack.has_slot(s));
    let highest = cards.iter().filter(in_range).filter_map(|c| c.slot).max();
    let cap = MAX_TILES - 1;
    if let Some(h) = highest {
        // `cards` is in slot order: one walk.
        let mut it = cards.iter().filter(in_range).peekable();
        for s in rack.first..=h {
            if out.len() >= cap {
                break;
            }
            let mut any = false;
            while let Some(c) = it.next_if(|c| c.slot == Some(s)) {
                any = true;
                out.push((format!("Slot {s}"), Some(s), Some(c.id)));
            }
            if !any {
                out.push((format!("Slot {s}"), Some(s), None));
            }
        }
    }
    let next = highest.map_or(Some(rack.first), |h| h.checked_add(1).filter(|n| *n <= last));
    if let Some(n) = next
        && out.len() < cap
    {
        out.push((format!("Slot {n}"), Some(n), None));
    }
    for c in cards.iter().filter(|c| !in_range(c)) {
        if out.len() >= cap {
            break;
        }
        let head = c.slot.map_or_else(|| "No slot".to_string(), |s| format!("Slot {s}"));
        out.push((head, None, Some(c.id)));
    }
    out
}

/// How many tiles rack `rack` shows (its own included), without making them.
pub(crate) fn tile_count(plc: &Plc, rack: &RackData) -> usize {
    1 + layout(plc, rack).len()
}

/// The tiles of rack `rack` (module docs).
pub fn rack_tiles(doc: &Document, plc: &Plc, rack: &RackData) -> Vec<Tile> {
    let mut out = vec![Tile {
        kind: TileKind::Rack(rack.id),
        ty: Some(rack.ty),
        type_name: rack.ty.shown().to_string(),
        slot: None,
        head: HEAD.into(),
        tag: rack.tag.clone(),
        what: rack.ty.shown().to_string(),
        range: plc.slot_count(rack).words().english(),
        squares: Vec::new(),
        counts: ChannelCounts::default(),
        pages: pages_of(doc, rack.id),
        checks: plc.checks_naming(rack.id).count(),
        place: first_place(doc, rack.id),
        drawn: !pages_of(doc, rack.id).is_empty(),
        kind_words: if rack.ty == CardType::Cpu { "CPU".into() } else { "bus coupler".into() },
        kind_said: Sentence::new(if rack.ty == CardType::Cpu { "CPU" } else { "bus coupler" }),
        title: rack.description.clone().unwrap_or_else(|| type_name(rack.ty).to_string()),
    }];
    for (head, slot, card) in layout(plc, rack) {
        match card.and_then(|c| plc.cards.get(&c)) {
            Some(c) => out.push(card_tile(doc, plc, c, head)),
            None => out.push(free_tile(slot.unwrap_or(rack.first))),
        }
    }
    out
}

/// The tiles of the cards in no rack (or naming a missing one), by tag.
pub fn unracked_tiles(doc: &Document, plc: &Plc) -> Vec<Tile> {
    plc.unracked_by_tag().into_iter().filter_map(|c| plc.cards.get(&c)).take(MAX_TILES).map(|c| card_tile(doc, plc, c, "No node".into())).collect()
}

/// One choice of Lists ▸ PLC's rack chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chip {
    Rack(DeviceId, String),
    /// The cards in no rack, and how many.
    NoRack(usize),
}

impl Chip {
    /// `-A01 CPU`, `No rack 2`.
    pub fn words(&self) -> String {
        match self {
            Chip::Rack(_, w) => w.clone(),
            Chip::NoRack(n) => format!("No node {n}"),
        }
    }

    /// The element name's part: the rack's tag, or `none`.
    pub fn element(&self, plc: &Plc) -> String {
        match self {
            Chip::Rack(r, _) => format!("ecad.plc.rack.{}", plc.racks.get(r).map_or("?", |x| x.tag.as_str())),
            Chip::NoRack(_) => "ecad.plc.rack.none".into(),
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
        let mut b = Backplane { supplied: super::edit::station_of(doc, node).and_then(|s| s.backplane_budget).map(|a| a.0), ..Backplane::default() };
        for c in plc.cards_of(node) {
            match super::edit::module_of(doc, c.id).and_then(|m| m.backplane_current) {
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

/// The rack chips: one per rack by tag, then `No rack n` when cards are in no rack.
pub fn chips(plc: &Plc) -> Vec<Chip> {
    let mut out: Vec<Chip> = plc.racks_by_tag().into_iter().map(|r| Chip::Rack(r.id, format!("{} {}", r.tag, r.ty.shown()))).collect();
    let n = plc.unracked_by_tag().len();
    if n > 0 {
        out.push(Chip::NoRack(n));
    }
    out
}

/// The tiles of a chip.
pub fn chip_tiles(doc: &Document, plc: &Plc, chip: &Chip) -> Vec<Tile> {
    match chip {
        Chip::Rack(r, _) => plc.racks.get(r).map(|rack| rack_tiles(doc, plc, rack)).unwrap_or_default(),
        Chip::NoRack(_) => unracked_tiles(doc, plc),
    }
}

/// The channels of a chip's slots, counted, without making its tiles.
pub fn chip_counts(plc: &Plc, chip: &Chip) -> ChannelCounts {
    match chip {
        Chip::Rack(r, _) => plc.cards_of(*r).into_iter().map(CardData::counts).sum(),
        Chip::NoRack(_) => plc.unracked_by_tag().into_iter().filter_map(|c| plc.cards.get(&c)).map(CardData::counts).sum(),
    }
}

/// Whether a Checks row is about `c`.
pub(crate) fn names(o: &Object, c: DeviceId) -> bool {
    *o == Object::Device(c)
}
