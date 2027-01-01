//! A terminal strip's typed data: the ordered list of what is on its rail, its jumper bars, parts and offer.
//!
//! # Semantics
//! - `items` is what is on the rail, in rail order: each [`StripItem`] a terminal block or an accessory, with an id of
//!   its own that no edit changes. What an item is, is its kind ([`StripItemKind`]); a terminal block says what it does
//!   to its wires ([`BlockFunction`]), and a fuse carries its rating. Nothing stores a rating's shown text:
//!   [`TerminalStrip::fuse_rating`] builds it from the fields (`6.3 A, T`).
//! - A terminal block is named by its position label, one block a label. The strip's connection points say which block
//!   they are on (`ConnectionPoint.label`) and which level and clamp (their key); the item does not list them. The list
//!   and the drawing are kept in step by the pass every edit ends with, not here.
//! - An accessory is where it is in the list; one that closes the strip stays last. One the strip's rule placed says so
//!   ([`Accessory::by_rule`]): only those does the rule move or take off.
//! - `numbering` is the strip's [`TerminalNumbering`], a block's own is over it. A new-number block gives the new number
//!   to the wires on its second clamp.
//! - `jumper_bars`: the strip's jumper bars by number 1…999 ([`crate::connectivity::jumper_bars`]), each a list of ends
//!   that name an item by id. [`TerminalStrip::positions_of`] is a bar as people write it (`1-4`).
//! - `bar_length` (positions per bought jumper bar, 2…50) and `marker_card` (markers per card, 1…100), each over the
//!   project's ([`StripDefaults`]).
//! - `parts`: what each accessory and the strip's jumper bars are bought as ([`StripPart`]); `terminal_parts`: what
//!   each terminal type other than feed-through is bought as (feed-through's is the device's main part). Each blank
//!   field takes the project's ([`crate::objects::parts::PartLine::over`]).
//! - `offer`: how many positions of each terminal type the strip offers, drawn or not (spares are the rest).
//! - A terminal type is named by the record the project keeps of it ([`TerminalTypeRef`]). One that the project has no record of, or that no
//!   library has, is a Checks row, not a read error.
//!
//! This module excludes reading a typed rating text ([`super::reading`]) and what a terminal accepts.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::connectivity::jumper_bars::{self, JumperBar, MAX_JUMPER_BAR};
use crate::naming::id::StripItemId;
use crate::objects::devices::protection::{Fuse, Protection, SingleFuse};
use crate::objects::parts::PartLine;
pub use crate::objects::styles::terminal::TerminalTypeRef;

/// Most characters of a position label that holds a fuse rating (`terminalblocklabel`'s bound).
pub(crate) const MAX_POSITION: usize = 16;

/// A strip position's label (`1`, `PE1`).
pub type PositionLabel = crate::naming::text::Text<MAX_POSITION>;

/// Most characters of a level's own label.
pub const MAX_LEVEL_LABEL: usize = 24;
/// A level's own label (`1.N`).
pub type LevelLabel = crate::naming::text::Text<MAX_LEVEL_LABEL>;

/// Most accessories one place (the start, the end, after a terminal block) is given.
pub const MAX_PLACE_ITEMS: usize = 8;
/// The range of a jumper bar's length in positions, and of a marker card's markers.
pub const BAR_LENGTHS: std::ops::RangeInclusive<u32> = 2..=50;
pub const CARD_SIZES: std::ops::RangeInclusive<u32> = 1..=100;
/// Most positions a strip offers, of every type together.
pub const MAX_OFFER: u32 = 999;

/// A strip of DIN-rail terminal blocks.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::{BlockFunction, Fuse, PositionLabel, StripItem, TerminalBlock, TerminalStrip, TerminalTypeRef};
/// use ecad_model::geometry::units::Amps;
/// use ecad_model::{LibraryId, StripItemId};
/// let fuse_type = TerminalTypeRef::of(LibraryId(1), "terminal_block_fuse");
/// let mut block = TerminalBlock::new(PositionLabel::new("3").unwrap(), fuse_type);
/// block.function = BlockFunction::Fuse(Fuse { rated_current: Some(Amps(4.0)), ..Fuse::default() });
/// let s = TerminalStrip { items: vec![StripItem::block(StripItemId(7), block)], ..TerminalStrip::default() };
/// assert_eq!(s.fuse_rating("3").as_deref(), Some("4 A"));
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalStrip {
    /// What is on its rail, in rail order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<StripItem>,
    /// How its terminal blocks number the wires through them, unless a block says otherwise.
    #[serde(default, skip_serializing_if = "TerminalNumbering::is_pass_through")]
    pub numbering: TerminalNumbering,
    /// Its jumper bars, by number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub jumper_bars: BTreeMap<u32, JumperBar>,
    /// Positions per bought jumper bar, over the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_length: Option<u32>,
    /// Markers per card, over the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker_card: Option<u32>,
    /// Each accessory's part and its jumper bars' part, over the project's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<StripPart, PartLine>,
    /// Each terminal type's part (not feed-through's), over the project's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminal_parts: Vec<TypePart>,
    /// The positions it offers, per terminal type.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offer: Vec<TypeCount>,
}

/// One thing on a strip's rail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StripItem {
    /// Its own identity: no edit changes it.
    pub id: StripItemId,
    pub kind: StripItemKind,
}

/// What an item is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StripItemKind {
    TerminalBlock(TerminalBlock),
    Accessory(Accessory),
}

impl StripItem {
    /// Terminal block `b` as an item.
    pub fn block(id: StripItemId, b: TerminalBlock) -> StripItem {
        StripItem { id, kind: StripItemKind::TerminalBlock(b) }
    }

    /// An accessory as an item (`closes`: it stays at the strip's end).
    pub fn accessory(id: StripItemId, item: GapItem, closes: bool) -> StripItem {
        StripItem { id, kind: StripItemKind::Accessory(Accessory { item, closes, by_rule: false }) }
    }

    /// The terminal block it is, if it is one.
    pub fn as_block(&self) -> Option<&TerminalBlock> {
        match &self.kind {
            StripItemKind::TerminalBlock(b) => Some(b),
            StripItemKind::Accessory(_) => None,
        }
    }

    /// The accessory it is, if it is one.
    pub fn as_accessory(&self) -> Option<&Accessory> {
        match &self.kind {
            StripItemKind::TerminalBlock(_) => None,
            StripItemKind::Accessory(a) => Some(a),
        }
    }

    /// Whether it is an accessory that closes the strip.
    pub fn closes(&self) -> bool {
        self.as_accessory().is_some_and(|a| a.closes)
    }
}

/// An accessory on the rail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accessory {
    pub item: GapItem,
    /// Whether it closes the strip: it stays last when terminal blocks are added.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closes: bool,
    /// Whether the strip's rule placed it: asked again, the rule moves it or takes it off. One a person placed stays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_rule: bool,
}

/// One terminal block on the rail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalBlock {
    /// Its position label (`1`, `PE1`), its own on the strip.
    pub label: PositionLabel,
    /// Its type: the library entry of its whole-block symbol.
    pub terminal_type: TerminalTypeRef,
    /// What it does to the wires on it.
    #[serde(default, skip_serializing_if = "BlockFunction::is_feed_through")]
    pub function: BlockFunction,
    /// Whether it carries a marker.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub marker: bool,
    /// Whether a terminal plan goes on to a new sheet at it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_sheet: bool,
    /// Its own part, over its type's ([`PartLine::over`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Box<PartLine>>,
    /// Its own numbering, over the strip's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbering: Option<TerminalNumbering>,
    /// Its levels' own labels, over the derived ones, by level.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<u8, LevelLabel>,
    /// Its values of a terminal block's user fields; left out while it has none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub user: crate::objects::user::UserValues,
}

impl TerminalBlock {
    /// A feed-through block of type `terminal_type` labelled `label`, with nothing else set.
    pub fn new(label: PositionLabel, terminal_type: TerminalTypeRef) -> TerminalBlock {
        TerminalBlock {
            label,
            terminal_type,
            function: BlockFunction::FeedThrough,
            marker: false,
            new_sheet: false,
            part: None,
            numbering: None,
            levels: BTreeMap::new(),
            user: BTreeMap::new(),
        }
    }

    /// Its fuse's rating, when it is a fuse with a value set.
    pub fn fuse(&self) -> Option<&Fuse> {
        match &self.function {
            BlockFunction::Fuse(f) if *f != Fuse::default() => Some(f),
            BlockFunction::Fuse(_) | BlockFunction::FeedThrough | BlockFunction::ProtectiveEarth | BlockFunction::Disconnect => None,
        }
    }

    /// Take over what `other` has and it has not: a marker, a new sheet, its own part and numbering, a fuse's rating (when
    /// it is a fuse), its levels' own labels and its user fields. For two blocks that become one.
    pub fn take(&mut self, other: &TerminalBlock) {
        self.marker |= other.marker;
        self.new_sheet |= other.new_sheet;
        if self.part.is_none() {
            self.part.clone_from(&other.part);
        }
        self.numbering = self.numbering.or(other.numbering);
        if self.fuse().is_none()
            && let (BlockFunction::Fuse(f), Some(rating)) = (&mut self.function, other.fuse())
        {
            *f = rating.clone();
        }
        for (n, t) in &other.levels {
            self.levels.entry(*n).or_insert_with(|| t.clone());
        }
        for (n, v) in &other.user {
            self.user.entry(*n).or_insert_with(|| v.clone());
        }
    }

    fn problem(&self) -> Option<String> {
        if let BlockFunction::Fuse(f) = &self.function
            && let Some(m) = Protection::Fuse(SingleFuse { rating: f.clone(), serves: None }).problem()
        {
            return Some(format!("fuse position {}: {m}", self.label));
        }
        self.levels.contains_key(&0).then(|| format!("position {} labels level 0; levels start at 1", self.label))
    }
}

/// What a terminal block does to the wires on it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockFunction {
    /// Joins them.
    #[default]
    FeedThrough,
    /// Joins them to the rail's protective earth.
    ProtectiveEarth,
    /// Joins them until it is opened.
    Disconnect,
    /// Joins them through a fuse: its rating (no field set: not rated yet).
    Fuse(Fuse),
}

impl BlockFunction {
    /// Whether it is the plain one.
    pub fn is_feed_through(&self) -> bool {
        *self == BlockFunction::FeedThrough
    }
}

crate::word_enum! {
    /// How a terminal block numbers the wires through it.
    ///
    /// # Semantics
    /// - `PassThrough` (`pass_through`): the wires on all its clamps are one net and carry one number.
    /// - `NewNumber` (`new_number`): the wires on its clamp 2 (and any later clamp) take a number of their own, from the
    ///   potential's sequence when the net carries one; its clamp 1 keeps the net's number.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum TerminalNumbering {
        #[default]
        PassThrough,
        NewNumber,
    }
}

impl TerminalNumbering {
    /// Whether it is the default, pass-through.
    pub fn is_pass_through(&self) -> bool {
        *self == TerminalNumbering::PassThrough
    }
}

/// The name typed for an accessory of one's own.
pub type AccessoryName = crate::objects::styles::StyleName;

/// Before the name of an accessory of one's own, in a text form.
const CUSTOM: &str = "custom:";

/// `name` as an accessory's own name: one line, not empty, with no comma (commands list accessories with commas).
fn accessory_name(name: &str) -> Option<AccessoryName> {
    AccessoryName::new(name.trim()).ok().filter(|n| !n.as_str().contains(','))
}

/// What a text names: one of `words` (in any case, spaces and `-` as `_`), else after `custom:` a name of one's own; a
/// built-in's own name after `custom:` is that built-in, so one kind has one form.
fn word_or_name<T: Clone>(text: &str, words: &[(T, &'static str)], custom: fn(AccessoryName) -> T) -> Option<T> {
    let word = |t: &str| {
        let t: String = t.trim().to_ascii_lowercase().chars().map(|c| if c == ' ' || c == '-' { '_' } else { c }).collect();
        words.iter().find(|(_, w)| *w == t).map(|(k, _)| k.clone())
    };
    let t = text.trim();
    match t.get(..CUSTOM.len()).filter(|p| p.eq_ignore_ascii_case(CUSTOM)) {
        Some(p) => {
            let name = t.get(p.len()..)?;
            word(name).or_else(|| accessory_name(name).map(custom))
        }
        None => word(t),
    }
}

/// Text in and out for an accessory kind: its word (`end_stop`), or `custom:` and the name.
macro_rules! accessory_text {
    ($name:ident, $what:literal) => {
        impl $name {
            /// The kind a text names; `None` for a word that names none.
            pub fn parse(text: &str) -> Option<$name> {
                word_or_name(text, &$name::BUILT_IN, $name::Custom)
            }

            /// In plain English: `end stop`, or the name of one of one's own.
            pub fn words(&self) -> String {
                self.own_name().map_or_else(|| self.to_string().replace('_', " "), ToString::to_string)
            }

            /// The name of one of one's own.
            pub fn own_name(&self) -> Option<&AccessoryName> {
                match self {
                    $name::Custom(n) => Some(n),
                    _ => None,
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                match self {
                    $name::Custom(n) => write!(f, "{CUSTOM}{n}"),
                    built_in => f.write_str($name::BUILT_IN.iter().find(|(k, _)| k == built_in).map_or("", |(_, w)| *w)),
                }
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                $name::parse(&text).ok_or_else(|| {
                    let mut allowed: Vec<&str> = $name::BUILT_IN.iter().map(|(_, w)| *w).collect();
                    allowed.push("custom:<name>");
                    serde::de::Error::custom(crate::naming::words::unknown_word_message(&text, $what, &allowed))
                })
            }
        }
    };
}

/// Which accessory: a part on the rail that is not a terminal block.
///
/// Its text form, stored and in commands, is its word (`end_stop`), or `custom:` and the name typed.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::GapItem;
/// assert_eq!(GapItem::parse("shield clamp"), Some(GapItem::ShieldClamp));
/// assert_eq!(GapItem::parse("custom:Cover").unwrap().to_string(), "custom:Cover");
/// // A built-in's own name is that built-in, so one kind has one form.
/// assert_eq!(GapItem::parse("custom:End stop"), Some(GapItem::EndStop));
/// assert_eq!(GapItem::parse("cover"), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GapItem {
    EndStop,
    EndPlate,
    Partition,
    StripLabel,
    TestPlug,
    ShieldClamp,
    /// A name typed for a part of one's own.
    Custom(AccessoryName),
}

impl GapItem {
    /// The built-in kinds, each with its word.
    pub const BUILT_IN: [(GapItem, &'static str); 6] = [
        (GapItem::EndStop, "end_stop"),
        (GapItem::EndPlate, "end_plate"),
        (GapItem::Partition, "partition"),
        (GapItem::StripLabel, "strip_label"),
        (GapItem::TestPlug, "test_plug"),
        (GapItem::ShieldClamp, "shield_clamp"),
    ];
}

accessory_text!(GapItem, "accessory");

/// What a strip buys besides its terminals: each kind of accessory, the PE end plate, and its jumper bars. Its text form is
/// as [`GapItem`]'s.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripPart {
    EndStop,
    EndPlate,
    /// The end plate after a PE position.
    EndPlatePe,
    Partition,
    Marker,
    StripLabel,
    JumperBar,
    TestPlug,
    ShieldClamp,
    /// Every accessory of this name.
    Custom(AccessoryName),
}

accessory_text!(StripPart, "strip part");

impl StripPart {
    /// The built-in parts, each with its word.
    pub const BUILT_IN: [(StripPart, &'static str); 9] = [
        (StripPart::EndStop, "end_stop"),
        (StripPart::EndPlate, "end_plate"),
        (StripPart::EndPlatePe, "end_plate_pe"),
        (StripPart::Partition, "partition"),
        (StripPart::Marker, "marker"),
        (StripPart::StripLabel, "strip_label"),
        (StripPart::JumperBar, "jumper_bar"),
        (StripPart::TestPlug, "test_plug"),
        (StripPart::ShieldClamp, "shield_clamp"),
    ];

    /// The part a gap item is bought as (`pe`: the end plate follows a PE position).
    pub fn of_gap(item: &GapItem, pe: bool) -> StripPart {
        match item {
            GapItem::EndStop => StripPart::EndStop,
            GapItem::EndPlate if pe => StripPart::EndPlatePe,
            GapItem::EndPlate => StripPart::EndPlate,
            GapItem::Partition => StripPart::Partition,
            GapItem::StripLabel => StripPart::StripLabel,
            GapItem::TestPlug => StripPart::TestPlug,
            GapItem::ShieldClamp => StripPart::ShieldClamp,
            GapItem::Custom(n) => StripPart::Custom(n.clone()),
        }
    }
}

/// A terminal type's part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypePart {
    pub terminal_type: TerminalTypeRef,
    pub part: PartLine,
}

/// How many positions of a terminal type a strip offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeCount {
    pub terminal_type: TerminalTypeRef,
    pub count: u32,
}

/// The project's defaults for every strip: what a strip's blank part fields, bar length and marker card take.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StripDefaults {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<StripPart, PartLine>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminal_parts: Vec<TypePart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_length: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker_card: Option<u32>,
}

impl StripDefaults {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == StripDefaults::default()
    }

    /// The part of terminal type `t`, when one is set.
    pub fn terminal_part(&self, t: TerminalTypeRef) -> Option<&PartLine> {
        self.terminal_parts.iter().find(|p| p.terminal_type == t).map(|p| &p.part)
    }

    /// The terminal types it names.
    pub fn types(&self) -> impl Iterator<Item = TerminalTypeRef> + '_ {
        self.terminal_parts.iter().map(|p| p.terminal_type)
    }

    /// Why it is not well formed, if it is not.
    pub fn problem(&self) -> Option<String> {
        sizes_problem(self.bar_length, self.marker_card)
            .or_else(|| parts_problem(&self.parts))
            .or_else(|| type_parts_problem(&self.terminal_parts))
            .map(|p| format!("strip defaults: {p}"))
    }
}

fn sizes_problem(bar_length: Option<u32>, marker_card: Option<u32>) -> Option<String> {
    if let Some(b) = bar_length.filter(|b| !BAR_LENGTHS.contains(b)) {
        return Some(format!("bar length {b} is out of range ({} to {})", BAR_LENGTHS.start(), BAR_LENGTHS.end()));
    }
    if let Some(c) = marker_card.filter(|c| !CARD_SIZES.contains(c)) {
        return Some(format!("marker card {c} is out of range ({} to {})", CARD_SIZES.start(), CARD_SIZES.end()));
    }
    None
}

fn parts_problem(parts: &BTreeMap<StripPart, PartLine>) -> Option<String> {
    parts.iter().find_map(|(k, p)| p.problem_in_pieces().map(|m| format!("part {k}: {m}")))
}

fn type_parts_problem(parts: &[TypePart]) -> Option<String> {
    let mut seen = BTreeSet::new();
    for p in parts {
        if !seen.insert(p.terminal_type) {
            return Some(format!("terminal type {} has two parts", p.terminal_type));
        }
        if let Some(m) = p.part.problem_in_pieces() {
            return Some(format!("terminal type {}: {m}", p.terminal_type));
        }
    }
    None
}

impl TerminalStrip {
    /// The terminal types it names: those of its blocks, those it offers and those it has parts for.
    pub fn types(&self) -> BTreeSet<TerminalTypeRef> {
        let blocks = self.blocks().map(|(_, b)| b.terminal_type);
        let parts = self.terminal_parts.iter().map(|p| p.terminal_type);
        blocks.chain(parts).chain(self.offer.iter().map(|o| o.terminal_type)).collect()
    }

    /// Put the blocks `moved` where their labels belong among the others, each with the accessories after it.
    pub fn place_by_label(&mut self, moved: &BTreeSet<StripItemId>) {
        if moved.is_empty() {
            return;
        }
        // What is before the first block, then each block with what follows it, then what closes the strip.
        let mut head = Vec::new();
        let mut runs: Vec<Vec<StripItem>> = Vec::new();
        let mut tail = Vec::new();
        for i in std::mem::take(&mut self.items) {
            if i.closes() {
                tail.push(i);
            } else if i.as_block().is_some() {
                runs.push(vec![i]);
            } else {
                runs.last_mut().unwrap_or(&mut head).push(i);
            }
        }
        let key =
            |r: &Vec<StripItem>| r.first().and_then(StripItem::as_block).map(|b| jumper_bars::natural_key(b.label.as_str())).unwrap_or_default();
        let (mut going, fixed): (Vec<_>, Vec<_>) =
            runs.into_iter().map(|r| (key(&r), r)).partition(|(_, r)| r.first().is_some_and(|i| moved.contains(&i.id)));
        going.sort_by(|a, b| a.0.cmp(&b.0));
        let mut going = going.into_iter().peekable();
        let mut out = head;
        for (k, run) in fixed {
            while let Some((_, r)) = going.next_if(|(g, _)| *g < k) {
                out.extend(r);
            }
            out.extend(run);
        }
        out.extend(going.flat_map(|(_, r)| r));
        out.extend(tail);
        self.items = out;
    }

    /// Its terminal blocks, in rail order.
    pub fn blocks(&self) -> impl DoubleEndedIterator<Item = (StripItemId, &TerminalBlock)> {
        self.items.iter().filter_map(|i| Some((i.id, i.as_block()?)))
    }

    /// Each terminal block, to change.
    pub fn blocks_mut(&mut self) -> impl Iterator<Item = &mut TerminalBlock> {
        self.items.iter_mut().filter_map(|i| match &mut i.kind {
            StripItemKind::TerminalBlock(b) => Some(b),
            StripItemKind::Accessory(_) => None,
        })
    }

    /// The terminal block labelled `position`.
    pub fn block(&self, position: &str) -> Option<&TerminalBlock> {
        self.blocks().map(|(_, b)| b).find(|b| b.label.as_str() == position)
    }

    /// The terminal block labelled `position`, to change.
    pub fn block_mut(&mut self, position: &str) -> Option<&mut TerminalBlock> {
        self.items.iter_mut().find_map(|i| match &mut i.kind {
            StripItemKind::TerminalBlock(b) if b.label.as_str() == position => Some(b),
            StripItemKind::TerminalBlock(_) | StripItemKind::Accessory(_) => None,
        })
    }

    /// How position `position` numbers the wires through it: its own, else the strip's.
    pub fn numbering_of(&self, position: &str) -> TerminalNumbering {
        self.block(position).and_then(|b| b.numbering).unwrap_or(self.numbering)
    }

    /// The fuse rating of position `position`, if it has one.
    pub fn fuse(&self, position: &str) -> Option<&Fuse> {
        self.block(position)?.fuse()
    }

    /// The fuse rating of position `position` as shown (`6.3 A, T`), if it has one.
    pub fn fuse_rating(&self, position: &str) -> Option<String> {
        self.fuse(position).map(ToString::to_string).filter(|t| !t.is_empty())
    }

    /// The own label of level `level` of position `position`, if it has one.
    pub fn level_label(&self, position: &str, level: u32) -> Option<&LevelLabel> {
        self.block(position)?.levels.get(&u8::try_from(level).ok()?)
    }

    /// Each terminal block's own numbering, by position label.
    pub fn own_numbering(&self) -> BTreeMap<&PositionLabel, TerminalNumbering> {
        self.blocks().filter_map(|(_, b)| Some((&b.label, b.numbering?))).collect()
    }

    /// Each level's own label, by position label and level.
    pub fn own_level_labels(&self) -> BTreeMap<(&PositionLabel, u8), &LevelLabel> {
        self.blocks().flat_map(|(_, b)| b.levels.iter().map(move |(n, t)| ((&b.label, *n), t))).collect()
    }

    /// The same strip with no rating: its fuses' and its numbering emptied; everything on its rail stays.
    pub fn unrated(&self) -> TerminalStrip {
        let mut s = TerminalStrip { numbering: TerminalNumbering::default(), ..self.clone() };
        for i in &mut s.items {
            if let StripItemKind::TerminalBlock(b) = &mut i.kind {
                b.numbering = None;
                if let BlockFunction::Fuse(f) = &mut b.function {
                    *f = Fuse::default();
                }
            }
        }
        s
    }

    /// Jumper bar `bar` as people write it, by position label in rail order (`1-4`, `7, 9, 11`).
    pub fn positions_of(&self, bar: &JumperBar) -> jumper_bars::Positions {
        jumper_bars::Positions::of_ends(self, &bar.ends)
    }

    /// The part of terminal type `t`, when one of its own is set.
    pub fn terminal_part(&self, t: TerminalTypeRef) -> Option<&PartLine> {
        self.terminal_parts.iter().find(|p| p.terminal_type == t).map(|p| &p.part)
    }

    /// How many positions of type `t` it offers (0 when the offer does not name it).
    pub fn offered(&self, t: TerminalTypeRef) -> u32 {
        self.offer.iter().find(|c| c.terminal_type == t).map_or(0, |c| c.count)
    }

    /// The positions it offers in all.
    pub fn offered_total(&self) -> u32 {
        self.offer.iter().fold(0u32, |a, c| a.saturating_add(c.count))
    }

    /// Why it is not well formed, if it is not: two items with one id, two terminal blocks with one label, an item after
    /// one that closes the strip, a fuse value out of range, a level label on level 0, a jumper bar number out of range,
    /// a jumper bar that is not well formed or names no terminal block of the strip, a size out of range, a part out of
    /// range, a terminal type with two parts or two counts, an offer of no positions or more than [`MAX_OFFER`].
    pub fn problem(&self) -> Option<String> {
        self.items_problem().or_else(|| self.bars_problem()).or_else(|| self.parts_problem())
    }

    fn items_problem(&self) -> Option<String> {
        let (mut ids, mut labels) = (BTreeSet::new(), BTreeSet::new());
        let mut closed = false;
        for i in &self.items {
            if !ids.insert(i.id) {
                return Some(format!("two items of the strip have the id {}", i.id));
            }
            if closed && !i.closes() {
                return Some(format!("item {} is after an accessory that closes the strip", i.id));
            }
            closed = i.closes();
            let Some(b) = i.as_block() else { continue };
            if !labels.insert(&b.label) {
                return Some(format!("two terminal blocks of the strip are labelled {}", b.label));
            }
            if let Some(m) = b.problem() {
                return Some(m);
            }
            if let Some(m) = b.part.as_ref().and_then(|p| p.problem()) {
                return Some(format!("terminal block {}: {m}", b.label));
            }
        }
        None
    }

    fn bars_problem(&self) -> Option<String> {
        if self.jumper_bars.is_empty() {
            return None;
        }
        let blocks: BTreeSet<StripItemId> = self.blocks().map(|(id, _)| id).collect();
        self.jumper_bars.iter().find_map(|(n, j)| {
            if *n == 0 || *n > MAX_JUMPER_BAR {
                return Some(format!("jumper bar {n} is out of range (1 to {MAX_JUMPER_BAR})"));
            }
            let lost =
                j.ends.iter().find(|e| !blocks.contains(&e.item)).map(|e| format!("joins {}, which is no terminal block of the strip", e.item));
            let m = j.problem().or(lost).or_else(|| j.part.as_ref().and_then(PartLine::problem_in_pieces))?;
            Some(format!("jumper bar {n}: {m}"))
        })
    }

    fn parts_problem(&self) -> Option<String> {
        let parts = sizes_problem(self.bar_length, self.marker_card)
            .or_else(|| parts_problem(&self.parts))
            .or_else(|| type_parts_problem(&self.terminal_parts));
        if parts.is_some() {
            return parts;
        }
        let mut seen = BTreeSet::new();
        for c in &self.offer {
            if !seen.insert(c.terminal_type) {
                return Some(format!("the offer counts terminal type {} twice", c.terminal_type));
            }
            if c.count == 0 {
                return Some(format!("the offer counts no positions of terminal type {}", c.terminal_type));
            }
        }
        (self.offered_total() > MAX_OFFER).then(|| format!("the offer is more than {MAX_OFFER} positions"))
    }
}

impl fmt::Display for TerminalStrip {
    /// Each rated position: `1: 4 A; 2: 6.3 A, T`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.blocks().filter_map(|(_, b)| Some(format!("{}: {}", b.label, b.fuse()?))).collect();
        f.write_str(&parts.join("; "))
    }
}
