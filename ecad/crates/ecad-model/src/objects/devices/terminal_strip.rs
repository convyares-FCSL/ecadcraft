//! A terminal strip's typed data: its fuse positions' ratings, how its terminal blocks number the wires through them,
//! its jumper bars, accessories, parts, offer and the labels of its levels.
//!
//! # Semantics
//! - `fuses` holds a fuse's typed rating by position label (`ConnectionPoint.label`); a position not listed
//!   has no rating. Nothing stores the shown text: [`TerminalStrip::fuse_rating`] builds it from the
//!   fields (`6.3 A, T`). A stored fuse with no field set, or a value out of range, is not well formed.
//! - `numbering` is the strip's [`TerminalNumbering`], `numbering_at` a position's own over it. A new-number block
//!   gives the new number to the wires on its second clamp.
//! - `jumper_bars`: the strip's jumper bars by number 1…999 ([`crate::connectivity::jumper_bars`]); they join its
//!   connection points.
//! - `accessories`: the gap items the user placed at the start, the end and after a position, and the positions that
//!   carry a marker ([`StripAccessories`]). Nothing is placed by a rule.
//! - `bar_length` (positions per bought jumper bar, 2…50) and `marker_card` (markers per card, 1…100), each over the
//!   project's ([`StripDefaults`]).
//! - `parts`: what each accessory and the strip's jumper bars are bought as ([`StripPart`]); `terminal_parts`: what
//!   each terminal type other than feed-through is bought as (feed-through's is the device's main part). Each blank
//!   field takes the project's ([`crate::objects::parts::PartLine::over`]).
//! - `offer`: how many positions of each terminal type the strip offers, drawn or not (spares are the rest).
//! - `level_labels`: a level's own label, by position and level, over the derived one.
//! - A terminal type is named by its library entry ([`TerminalTypeRef`]): which entries exist is the libraries'
//!   business, so a stored type no library has is a Checks row, not a read error.
//! - A label a key names that the strip no longer has is kept and is a Checks row (an orphan), never a read error.
//!
//! This module excludes reading a typed rating text ([`super::reading`]), which
//! positions are fuse positions (the strip's drawn symbols say that), and what a terminal accepts.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::connectivity::jumper_bars::{JumperBar, MAX_JUMPER_BAR};
use crate::naming::prefix::SymbolId;
use crate::objects::devices::protection::{Fuse, Protection};
use crate::objects::parts::PartLine;

/// Most characters of a position label that holds a fuse rating (`terminalblocklabel`'s bound).
pub(crate) const MAX_POSITION: usize = 16;

/// A strip position's label (`1`, `PE1`).
pub type PositionLabel = crate::naming::text::Text<MAX_POSITION>;

/// Most characters of a level's own label.
pub const MAX_LEVEL_LABEL: usize = 24;
/// A level's own label (`1.N`).
pub type LevelLabel = crate::naming::text::Text<MAX_LEVEL_LABEL>;

/// Most gap items one place holds.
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
/// use ecad_model::objects::devices::{Fuse, PositionLabel, TerminalStrip};
/// use ecad_model::geometry::units::Amps;
/// let mut s = TerminalStrip::default();
/// s.fuses.insert(PositionLabel::new("3").unwrap(), Fuse { rated_current: Some(Amps(4.0)), ..Fuse::default() });
/// assert_eq!(s.fuse_rating("3").as_deref(), Some("4 A"));
/// assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"fuses":{"3":{"rated_current":4.0}}}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalStrip {
    /// Each fuse position's rating, by position label.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fuses: BTreeMap<PositionLabel, Fuse>,
    /// How its terminal blocks number the wires through them, unless a position says otherwise.
    #[serde(default, skip_serializing_if = "TerminalNumbering::is_pass_through")]
    pub numbering: TerminalNumbering,
    /// A position's own numbering, over the strip's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub numbering_at: BTreeMap<PositionLabel, TerminalNumbering>,
    /// Its jumper bars, by number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub jumper_bars: BTreeMap<u32, JumperBar>,
    /// The accessories placed on it.
    #[serde(default, skip_serializing_if = "StripAccessories::is_empty")]
    pub accessories: StripAccessories,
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
    /// A level's own label, by position and level.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub level_labels: BTreeMap<PositionLabel, BTreeMap<u8, LevelLabel>>,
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

crate::word_enum! {
    /// An accessory placed in a gap of a strip: at its start, its end or after a position.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum GapItem {
        EndStop,
        EndPlate,
        Partition,
        StripLabel,
    }
}

crate::word_enum! {
    /// What a strip buys besides its terminals: each accessory, the PE end plate, and its jumper bars.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum StripPart {
        EndStop,
        EndPlate,
        /// The end plate after a PE position.
        EndPlatePe,
        Partition,
        Marker,
        StripLabel,
        Jumper,
    }
}

impl StripPart {
    /// The part a gap item is bought as (`pe`: the end plate follows a PE position).
    pub fn of_gap(item: GapItem, pe: bool) -> StripPart {
        match item {
            GapItem::EndStop => StripPart::EndStop,
            GapItem::EndPlate if pe => StripPart::EndPlatePe,
            GapItem::EndPlate => StripPart::EndPlate,
            GapItem::Partition => StripPart::Partition,
            GapItem::StripLabel => StripPart::StripLabel,
        }
    }
}

/// A terminal type: the library entry of its whole-terminal symbol (its library and its definition there, the same
/// identity a placed symbol's origin has).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TerminalTypeRef(pub SymbolId);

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

/// The accessories placed on a strip.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StripAccessories {
    /// Before its first position.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start: Vec<GapItem>,
    /// After its last position.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub end: Vec<GapItem>,
    /// After a position, by its label.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub after: BTreeMap<PositionLabel, Vec<GapItem>>,
    /// The positions that carry a marker.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub markers: BTreeSet<PositionLabel>,
}

impl StripAccessories {
    /// Whether nothing is placed.
    pub fn is_empty(&self) -> bool {
        self.start.is_empty() && self.end.is_empty() && self.after.is_empty() && self.markers.is_empty()
    }

    fn problem(&self) -> Option<String> {
        let places = [("start", &self.start), ("end", &self.end)].into_iter().map(|(w, v)| (w.to_string(), v));
        if let Some(l) = self.after.iter().find(|(_, v)| v.is_empty()).map(|(l, _)| l) {
            return Some(format!("the accessory place after {l} holds no items"));
        }
        for (place, items) in places.chain(self.after.iter().map(|(l, v)| (format!("after {l}"), v))) {
            if items.len() > MAX_PLACE_ITEMS {
                return Some(format!("the accessory place {place} holds more than {MAX_PLACE_ITEMS} items"));
            }
        }
        None
    }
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
    parts.iter().find_map(|(k, p)| p.problem().map(|m| format!("part {}: {m}", crate::naming::words::Word::word(*k))))
}

fn type_parts_problem(parts: &[TypePart]) -> Option<String> {
    let mut seen = BTreeSet::new();
    for p in parts {
        if !seen.insert(p.terminal_type) {
            return Some(format!("terminal type {} has two parts", p.terminal_type.0));
        }
        if let Some(m) = p.part.problem() {
            return Some(format!("terminal type {}: {m}", p.terminal_type.0));
        }
    }
    None
}

impl TerminalStrip {
    /// How position `position` numbers the wires through it: its own, else the strip's.
    pub fn numbering_of(&self, position: &str) -> TerminalNumbering {
        self.numbering_at.iter().find(|(l, _)| l.as_str() == position).map_or(self.numbering, |(_, n)| *n)
    }

    /// The fuse rating of position `position`, if it has one.
    pub fn fuse(&self, position: &str) -> Option<&Fuse> {
        self.fuses.iter().find(|(l, _)| l.as_str() == position).map(|(_, f)| f)
    }

    /// The fuse rating of position `position` as shown (`6.3 A, T`), if it has one.
    pub fn fuse_rating(&self, position: &str) -> Option<String> {
        self.fuse(position).map(ToString::to_string).filter(|t| !t.is_empty())
    }

    /// The own label of level `level` of position `position`, if it has one.
    pub fn level_label(&self, position: &str, level: u32) -> Option<&LevelLabel> {
        let n = u8::try_from(level).ok()?;
        self.level_labels.iter().find(|(l, _)| l.as_str() == position).and_then(|(_, m)| m.get(&n))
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

    /// The strip with every label `map` (old → new) moves relabelled: fuse ratings, own numbering, the accessories
    /// after a position (two places landing on one label merge their items, at most [`MAX_PLACE_ITEMS`]), markers and
    /// level labels. A new label that is no valid position label leaves the entry where it is. Jumper bars name
    /// positions inside their items and are rewritten by their owner, which knows the plan order.
    pub fn relabelled(&self, map: &BTreeMap<String, String>) -> TerminalStrip {
        let moved = |l: &PositionLabel| map.get(l.as_str()).and_then(|n| PositionLabel::new(n).ok()).unwrap_or_else(|| l.clone());
        let mut after: BTreeMap<PositionLabel, Vec<GapItem>> = BTreeMap::new();
        for (l, items) in &self.accessories.after {
            let slot = after.entry(moved(l)).or_default();
            slot.extend(items.iter().copied());
            slot.truncate(MAX_PLACE_ITEMS);
        }
        let mut level_labels: BTreeMap<PositionLabel, BTreeMap<u8, LevelLabel>> = BTreeMap::new();
        for (l, m) in &self.level_labels {
            level_labels.entry(moved(l)).or_default().extend(m.iter().map(|(n, t)| (*n, t.clone())));
        }
        TerminalStrip {
            fuses: self.fuses.iter().map(|(l, f)| (moved(l), f.clone())).collect(),
            numbering_at: self.numbering_at.iter().map(|(l, n)| (moved(l), *n)).collect(),
            accessories: StripAccessories {
                after,
                markers: self.accessories.markers.iter().map(moved).collect(),
                ..self.accessories.clone()
            },
            level_labels,
            ..self.clone()
        }
    }

    /// Why it is not well formed, if it is not: a fuse with no field set or a value out of range, a jumper bar number
    /// out of range or a jumper bar that is not well formed, an accessory place empty or over its bound, a size out of
    /// range, a part out of range, a terminal type with two parts or two counts, an offer of no positions or more than
    /// [`MAX_OFFER`], or a level label on level 0.
    pub fn problem(&self) -> Option<String> {
        for (p, f) in &self.fuses {
            if *f == Fuse::default() {
                return Some(format!("fuse position {p} holds a rating with no value"));
            }
            if let Some(m) = Protection::Fuse(f.clone()).problem() {
                return Some(format!("fuse position {p}: {m}"));
            }
        }
        for (n, j) in &self.jumper_bars {
            if *n == 0 || *n > MAX_JUMPER_BAR {
                return Some(format!("jumper bar {n} is out of range (1 to {MAX_JUMPER_BAR})"));
            }
            if let Some(m) = j.positions.problem() {
                return Some(format!("jumper bar {n}: {m}"));
            }
            if let Some(m) = j.part.as_ref().and_then(PartLine::problem) {
                return Some(format!("jumper bar {n}: {m}"));
            }
        }
        if let Some(m) = self.accessories.problem() {
            return Some(m);
        }
        if let Some(m) = sizes_problem(self.bar_length, self.marker_card).or_else(|| parts_problem(&self.parts)) {
            return Some(m);
        }
        if let Some(m) = type_parts_problem(&self.terminal_parts) {
            return Some(m);
        }
        let mut seen = BTreeSet::new();
        for c in &self.offer {
            if !seen.insert(c.terminal_type) {
                return Some(format!("the offer counts terminal type {} twice", c.terminal_type.0));
            }
            if c.count == 0 {
                return Some(format!("the offer counts no positions of terminal type {}", c.terminal_type.0));
            }
        }
        if self.offered_total() > MAX_OFFER {
            return Some(format!("the offer is more than {MAX_OFFER} positions"));
        }
        for (p, m) in &self.level_labels {
            if m.is_empty() {
                return Some(format!("position {p} holds no level labels"));
            }
            if m.contains_key(&0) {
                return Some(format!("position {p} labels level 0; levels start at 1"));
            }
        }
        None
    }
}

impl fmt::Display for TerminalStrip {
    /// Each rated position: `1: 4 A; 2: 6.3 A, T`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.fuses.iter().map(|(p, x)| format!("{p}: {x}")).collect();
        f.write_str(&parts.join("; "))
    }
}
