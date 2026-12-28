//! Terminal strip accessories and jumper bars: end stops, end plates, partitions, strip labels and markers placed by
//! the user, jumper bars (jumpers) owned by the strip, and their part data. All of it is the strip's typed data
//! ([`ecad_model::objects::devices::TerminalStrip`]); this module reads and checks it and derives a strip's places,
//! jumper bars, BOM rows and checks.
//!
//! # Semantics
//! - Places ([`Spot`]) are read off the strip's list of items: the accessories before the first position, after a position
//!   up to the next one, and those that close the strip; a marker is on its position. At most [`MAX_ITEMS`] items a
//!   place. Nothing is placed by a rule.
//! - Part data: each [`StripPart`]'s part is the strip's over the project's ([`PartLine::over`]: each blank field takes
//!   the project's); a jumper bar's own part is over that. Bars per jumper bar `ceil(span / bar)`, bar from the
//!   strip's `bar_length`, else the project's, else [`DEFAULT_BAR`]. Bars bought per part: each row (a run longer
//!   than a bar) whole, the shorter pieces cut from the rows' offcuts and then from new bars.
//! - Nothing here refuses because of a check; a jumper bar's missing positions and crossings are Checks rows.
//!
//! This module excludes drawing (`jumper_bar_lines`) and commands (`ecad_engine::terminal_strips::commands`).

use ecad_model::objects::parts::{DATASHEET, LINK};
use std::collections::{BTreeMap, BTreeSet};

use crate::reports::Agreed;
use crate::reports::bom::Qty;
use crate::reports::same_text;
use ecad_model::connectivity::jumper_bars::{self, BarEnd, Positions};
use ecad_model::objects::devices::{GapItem, StripDefaults, StripItem, StripItemKind, StripPart, TerminalStrip};
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::parts::{OnBom, PartField, PartLine};
use ecad_model::{DeviceId, Document, IdAllocator, Op};

use crate::CmdError;
use crate::checks::Sentence;
use crate::terminal_strips::items;
use crate::terminal_strips::strip_model::BlockRow;
use crate::terminal_strips::terminal_blocks as tt;

/// Most items one place holds.
pub const MAX_ITEMS: usize = ecad_model::objects::devices::MAX_PLACE_ITEMS;
/// Most characters of one accessory in a list of them: `custom:`, a name, and the space around it.
const MAX_WORD: usize = ecad_model::objects::styles::MAX_NAME_CHARS + 16;
/// Most characters of a position label.
pub const MAX_LABEL_CHARS: usize = 16;
/// The jumper bar size when neither the strip nor the project sets one.
pub const DEFAULT_BAR: usize = 10;

/// An accessory placed on a strip; written as its word (`end_stop`), or `custom:` and its name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Acc {
    /// One in a gap.
    Gap(GapItem),
    /// One on a position.
    Marker,
}

const MARKER: &str = "marker";

impl std::fmt::Display for Acc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Acc::Gap(g) => g.fmt(f),
            Acc::Marker => f.write_str(MARKER),
        }
    }
}

impl serde::Serialize for Acc {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Acc {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = <String as serde::Deserialize>::deserialize(d)?;
        Acc::parse(&t).ok_or_else(|| serde::de::Error::custom(format!("\"{}\" is not an accessory", shown(&t))))
    }
}

impl schemars::JsonSchema for Acc {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Acc".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": format!("{GAP_WORDS} or marker"),
        })
    }
}

/// The words of what goes in a gap.
const GAP_WORDS: &str = "end_stop, end_plate, partition, strip_label, test_plug, shield_clamp, custom:<name>";

impl Acc {
    /// In words: `end stop`; one of one's own by its name.
    pub fn words(&self) -> Sentence {
        let words = match self {
            Acc::Gap(GapItem::Custom(n)) => return Sentence::subject(n.as_str()),
            Acc::Gap(GapItem::EndStop) => "end stop",
            Acc::Gap(GapItem::EndPlate) => "end plate",
            Acc::Gap(GapItem::Partition) => "partition",
            Acc::Gap(GapItem::StripLabel) => "strip label",
            Acc::Gap(GapItem::TestPlug) => "test plug",
            Acc::Gap(GapItem::ShieldClamp) => "shield clamp",
            Acc::Marker => "marker",
        };
        Sentence::new(words)
    }

    /// `n` of them: `1 end stop`, `2 end stops`; of one's own, `2 \u{d7} Cover`.
    pub(crate) fn counted(&self, n: usize) -> Sentence {
        let (one, many) = match self {
            Acc::Gap(GapItem::Custom(name)) => return Sentence::new("{n} \u{d7} {name}").with("n", n).with("name", name.as_str()),
            Acc::Gap(GapItem::EndStop) => ("1 end stop", "{n} end stops"),
            Acc::Gap(GapItem::EndPlate) => ("1 end plate", "{n} end plates"),
            Acc::Gap(GapItem::Partition) => ("1 partition", "{n} partitions"),
            Acc::Gap(GapItem::StripLabel) => ("1 strip label", "{n} strip labels"),
            Acc::Gap(GapItem::TestPlug) => ("1 test plug", "{n} test plugs"),
            Acc::Gap(GapItem::ShieldClamp) => ("1 shield clamp", "{n} shield clamps"),
            Acc::Marker => ("1 marker", "{n} markers"),
        };
        if n == 1 { Sentence::new(one) } else { Sentence::new(many).with("n", n) }
    }

    /// The BOM description when none is given.
    pub fn description(&self) -> Sentence {
        let words = match self {
            Acc::Gap(GapItem::Custom(_)) => return self.words(),
            Acc::Gap(GapItem::EndStop) => "End stop",
            Acc::Gap(GapItem::EndPlate) => "End plate",
            Acc::Gap(GapItem::Partition) => "Partition plate",
            Acc::Gap(GapItem::StripLabel) => "Strip label",
            Acc::Gap(GapItem::TestPlug) => "Test plug",
            Acc::Gap(GapItem::ShieldClamp) => "Shield clamp",
            Acc::Marker => "Marker",
        };
        Sentence::new(words)
    }

    /// The mark in a plan's Terminal cell (as text).
    pub fn mark(&self) -> &'static str {
        match self {
            Acc::Gap(GapItem::EndStop) => "\u{2016}",
            Acc::Gap(GapItem::EndPlate) => "\u{2502}",
            Acc::Gap(GapItem::Partition) => "\u{2501}",
            Acc::Gap(GapItem::StripLabel | GapItem::TestPlug | GapItem::ShieldClamp | GapItem::Custom(_)) => "\u{25a1}",
            Acc::Marker => "\u{25ad}",
        }
    }

    /// Read one accessory (its word in any case, spaces and `-` as `_`; `custom:` and a name).
    pub fn parse(word: &str) -> Option<Acc> {
        if word.trim().eq_ignore_ascii_case(MARKER) { Some(Acc::Marker) } else { GapItem::parse(word).map(Acc::Gap) }
    }

    /// The part it is bought as (`pe`: an end plate after a PE position).
    pub fn part(&self, pe: bool) -> StripPart {
        match self {
            Acc::Gap(g) => StripPart::of_gap(g, pe),
            Acc::Marker => StripPart::Marker,
        }
    }
}

/// A place of a strip: its start, its end, the gap after a position, or a position (its marker).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Spot {
    Start,
    End,
    After(String),
    On(String),
}

impl Spot {
    /// The `gap` value in JSON: `start`, `end` or the label.
    pub fn gap(&self) -> String {
        match self {
            Spot::Start => "start".into(),
            Spot::End => "end".into(),
            Spot::After(l) | Spot::On(l) => l.clone(),
        }
    }

    pub fn label(&self) -> Option<&str> {
        match self {
            Spot::After(l) | Spot::On(l) => Some(l),
            Spot::Start | Spot::End => None,
        }
    }

    pub fn is_on(&self) -> bool {
        matches!(self, Spot::On(_))
    }

    /// In words: `start`, `end`, `after 4`, `on 4`.
    pub fn words(&self) -> String {
        match self {
            Spot::Start => "start".into(),
            Spot::End => "end".into(),
            Spot::After(l) => format!("after {l}"),
            Spot::On(l) => format!("on {l}"),
        }
    }

    /// The accessories `strip`, whose positions are `order`, holds at this place (a marked position: one marker). A block
    /// that is no position (only a jumper bar names it) is no place: what follows it is after the position before it.
    pub fn items(&self, strip: &TerminalStrip, order: &[String]) -> Vec<Acc> {
        if let Spot::On(l) = self {
            return if strip.block(l).is_some_and(|b| b.marker) { vec![Acc::Marker] } else { Vec::new() };
        }
        self.held(strip, order).iter().filter_map(|i| strip.items.get(*i)?.as_accessory()).map(|a| Acc::Gap(a.item.clone())).collect()
    }

    /// Where in the list this gap's accessories are.
    fn held(&self, strip: &TerminalStrip, order: &[String]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut last: Option<&str> = None;
        for (i, item) in strip.items.iter().enumerate() {
            match &item.kind {
                StripItemKind::TerminalBlock(b) => last = order.iter().find(|o| **o == *b.label.as_str()).map(String::as_str).or(last),
                StripItemKind::Accessory(a) => {
                    let here = match self {
                        Spot::Start => !a.closes && last.is_none(),
                        Spot::End => a.closes,
                        Spot::After(l) => !a.closes && last == Some(l.as_str()),
                        Spot::On(_) => false,
                    };
                    if here {
                        out.push(i);
                    }
                }
            }
        }
        out
    }

    /// `strip`, whose positions are `order`, with `items` at this place (empty: none). An accessory that was there already
    /// keeps its identity; a new one takes its id from `ids`.
    ///
    /// # Errors
    /// A position the strip does not have.
    pub fn put(&self, strip: &mut TerminalStrip, order: &[String], items: &[Acc], ids: &mut IdAllocator) -> Result<(), CmdError> {
        if let Spot::On(l) = self {
            strip.block_mut(l).ok_or_else(|| label_refusal(l))?.marker = items.contains(&Acc::Marker);
            return Ok(());
        }
        let held = self.held(strip, order);
        let mut was: Vec<StripItem> = held.iter().filter_map(|i| strip.items.get(*i).cloned()).collect();
        let mut i = 0;
        strip.items.retain(|_| {
            i += 1;
            !held.contains(&(i - 1))
        });
        let at = match self {
            Spot::Start => 0,
            Spot::End => strip.items.len(),
            Spot::After(l) | Spot::On(l) => {
                strip.items.iter().position(|i| i.as_block().is_some_and(|b| b.label.as_str() == l)).ok_or_else(|| label_refusal(l))? + 1
            }
        };
        let closes = *self == Spot::End;
        let new: Vec<StripItem> = items
            .iter()
            .filter_map(|a| if let Acc::Gap(g) = a { Some(g) } else { None })
            .map(|g| match was.iter().position(|i| i.as_accessory().is_some_and(|a| a.item == *g)) {
                Some(k) => was.remove(k),
                None => StripItem::accessory(ids.fresh(), g.clone(), closes),
            })
            .collect();
        strip.items.splice(at..at, new);
        Ok(())
    }
}

fn shown(text: &str) -> String {
    let s: String = text.chars().take(24).collect();
    if text.chars().count() > 24 { format!("{s}\u{2026}") } else { s }
}

fn label_refusal(l: &str) -> CmdError {
    CmdError::refused(format!("\"{}\" is not a position label. A label has 1 to {MAX_LABEL_CHARS} characters, no spaces or commas.", shown(l)))
}

/// Check a position label used in an `at`.
///
/// # Errors
/// Empty, longer than [`MAX_LABEL_CHARS`], or with spaces, control characters or `,`.
pub fn check_label(l: &str) -> Result<(), CmdError> {
    if l.is_empty() || l.chars().count() > MAX_LABEL_CHARS || l.chars().any(|c| c.is_whitespace() || c.is_control() || c == ',') {
        return Err(label_refusal(l));
    }
    Ok(())
}

/// Read the items of a place (`on`: a position's, else a gap's).
///
/// # Errors
/// More than [`MAX_ITEMS`], or a word not allowed at that place, in words with the way forward.
pub fn parse_items(text: &str, on: bool) -> Result<Vec<Acc>, CmdError> {
    if text.chars().count() > MAX_ITEMS * MAX_WORD {
        return Err(CmdError::refused(format!("A place holds at most {MAX_ITEMS} accessories.")));
    }
    let mut out = Vec::new();
    for w in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        if out.len() >= MAX_ITEMS {
            return Err(CmdError::refused(format!("A place holds at most {MAX_ITEMS} accessories.")));
        }
        let a = Acc::parse(w);
        match (a, on) {
            (Some(Acc::Marker), true) => out.push(Acc::Marker),
            (Some(Acc::Marker), false) => {
                return Err(CmdError::refused(format!("A marker goes on a position, not in a gap. Write one of {GAP_WORDS}.")));
            }
            (Some(a), true) => {
                return Err(CmdError::refused(format!(
                    "{} goes in a gap, not on a position. Only marker goes on a position.",
                    a.description().english()
                )));
            }
            (Some(a), false) => out.push(a),
            (None, false) => {
                return Err(CmdError::refused(format!("\"{}\" is not an accessory. Write one of {GAP_WORDS}.", shown(w))));
            }
            (None, true) => return Err(CmdError::refused(format!("\"{}\" is not an accessory. Only marker goes on a position.", shown(w)))),
        }
    }
    Ok(out)
}

/// Every position label of strip `c` in rail order: its drawn terminals and its spares.
pub fn positions(doc: &Document, c: DeviceId) -> Vec<String> {
    let drawn = tt::positions(doc, c);
    let mut labels: BTreeSet<String> = drawn.iter().map(|p| p.label.clone()).collect();
    if let Some((s, o)) = crate::terminal_strips::strip_of(doc, c).and_then(|s| Some((s, crate::terminal_strips::Offer::of_entries(&s.offer)?))) {
        let listed = crate::terminal_strips::strip_model::listed(s);
        let at: Vec<(&str, &'static tt::BlockType)> = drawn.iter().map(|p| (p.label.as_str(), p.ty)).collect();
        labels.extend(crate::terminal_strips::strip_model::spare_positions(&o, &at, &listed).into_iter().map(|(l, _)| l));
    }
    let rail = items::rail(doc, c);
    let mut out: Vec<String> = labels.into_iter().collect();
    out.sort_by_cached_key(|l| rail.key(l));
    out
}

/// A jumper bar's positions without the items written as `drop` (**Drop missing levels**); empty when nothing is
/// left.
pub(crate) fn drop_items(p: &Positions, drop: &[String]) -> Positions {
    Positions(p.0.iter().filter(|i| !drop.contains(&i.text())).cloned().collect())
}

// ---------------------------------------------------------------- derived

/// One jumper bar of a strip, resolved against its positions.
#[derive(Debug, Clone, PartialEq)]
pub struct JumperBarInfo {
    pub n: u32,
    /// As shown: `1-4`, `7, 9, 11`.
    pub text: String,
    /// Whether the schematic pages draw it; a hidden one is on the plan and the strip page, joins its nets and is bought.
    pub shown: bool,
    /// The strip's positions it names, in plan order.
    pub labels: Vec<String>,
    /// Plan indexes of its first and last position (positions only, not gap rows).
    pub first: usize,
    pub last: usize,
    pub span: usize,
    /// Its line beside the terminals, from 0: two jumper bars that pass one plan row are on two lanes, whatever levels
    /// they are on.
    pub lane: usize,
    /// Which run of its level it is part of, for the bars bought: jumper bars that meet end to end are one.
    run: usize,
    /// The ends it joins: each a plan row and a clamp of it.
    ends: BTreeSet<(usize, u8)>,
    /// The levels it names.
    levels: BTreeSet<u32>,
    pub bars: usize,
    /// Its part: its own over the strip's jumper part over the project's.
    pub part: PartLine,
    /// Labels it names that the strip does not have (`jumper-bar-orphan`).
    pub missing: Vec<String>,
    /// Partitions inside its span, by the label they follow (`jumper-bar-across-partition`).
    pub crosses: Vec<String>,
    /// The level it runs on (`None` for a cross-level jumper bar).
    pub level: Option<u32>,
    /// A cross-level jumper bar's levels (one position, `1.1-1.3`).
    pub cross: Option<(u32, u32)>,
}

impl JumperBarInfo {
    /// Its part number, when known.
    pub fn manufacturer_part_no(&self) -> Option<String> {
        self.part.manufacturer_part_no().map(str::to_string)
    }

    /// The first and last plan row it joins; `None` when the strip has none of the terminals it names.
    pub fn rows(&self) -> Option<(usize, usize)> {
        Some((self.ends.first()?.0, self.ends.last()?.0))
    }

    /// Whether it joins the terminal of plan row `i`.
    pub fn joins(&self, i: usize) -> bool {
        self.ends.range((i, 0)..=(i, u8::MAX)).next().is_some()
    }

    /// The clamps it joins of the terminal of plan row `i`, lowest first.
    pub fn clamps_at(&self, i: usize) -> impl Iterator<Item = u8> + '_ {
        self.ends.range((i, 0)..=(i, u8::MAX)).map(|(_, clamp)| *clamp)
    }

    /// Whether it names level `n` of any position.
    pub fn names_level(&self, n: u32) -> bool {
        self.levels.contains(&n)
    }
}

/// The jumper bars of a strip, and the bars bought for them.
const JUMPER_BARS: &str = "{links} ({bars})";

/// One accessory BOM row of a strip.
#[derive(Debug, Clone, PartialEq)]
pub struct AccBom {
    /// Which: the plain end plate's word for one after a PE position too.
    pub accessory: StripPart,
    pub description: String,
    /// The words of `description`, when ECAD worked them out: they print in the drawing language.
    pub worked: Option<Sentence>,
    /// Whether `description` is the part's own words, not a default.
    pub described: bool,
    pub manufacturer_part_no: Option<String>,
    pub manufacturer: Option<String>,
    /// Who it is bought from and its code there: jumper bars cut together may each name their own.
    pub supplier_part_no: Option<Agreed>,
    pub supplier: Option<Agreed>,
    /// Its web addresses.
    pub datasheet: Option<Agreed>,
    pub link: Option<Agreed>,
    /// The accessories, marker cards or bars there are.
    pub qty: usize,
    /// How many of the part each of them takes.
    pub each: Qty,
    /// The sizes it is sold in.
    pub pack_size: ecad_model::objects::bom::PackSizes,
    /// Where the BOM lists it, when that was chosen.
    pub on_bom: Option<OnBom>,
}

/// A strip's accessories and jumper bars.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StripAcc {
    pub start: Vec<Acc>,
    pub end: Vec<Acc>,
    /// Gap items after positions the strip has, by label.
    pub after: BTreeMap<String, Vec<Acc>>,
    /// Positions with a marker.
    pub markers: BTreeSet<String>,
    pub jumper_bars: Vec<JumperBarInfo>,
    pub bom: Vec<AccBom>,
    /// What the strip's rule places that it does not have ([`super::rule`]); nothing while no rule is set.
    pub lacking: BTreeMap<Acc, usize>,
    /// Placed items with no part number (a `required-blank` row, `strip.accessory_manufacturer_part_no`).
    pub no_part: usize,
    /// Bar size in use.
    pub bar: usize,
    /// The bars its jumper bars are cut from: links meeting in a lane are one run, runs cut from whole bars.
    pub bar_count: usize,
    /// The part number each placed gap item shows (`end_plate_pe` when an end plate follows a PE
    /// position and that part is known).
    pub parts: BTreeMap<StripPart, String>,
    /// The manufacturer each placed gap item shows.
    pub makers: BTreeMap<StripPart, String>,
}

impl StripAcc {
    /// The part number of a gap row: `acc` in a gap, `pe_before` when the position before it is
    /// PE.
    pub(crate) fn gap_part(&self, acc: &Acc, pe_before: bool) -> Option<&String> {
        if *acc == Acc::Gap(GapItem::EndPlate)
            && pe_before
            && let Some(p) = self.parts.get(&StripPart::EndPlatePe)
        {
            return Some(p);
        }
        self.parts.get(&acc.part(false))
    }

    /// The manufacturer of a gap row's part ([`StripAcc::gap_part`]), when one is given.
    pub(crate) fn gap_maker(&self, acc: &Acc, pe_before: bool) -> Option<&String> {
        let pe = *acc == Acc::Gap(GapItem::EndPlate) && pe_before && self.parts.contains_key(&StripPart::EndPlatePe);
        self.makers.get(&if pe { StripPart::EndPlatePe } else { acc.part(false) })
    }

    /// How many gap rows the plan shows.
    pub fn gap_rows(&self) -> usize {
        self.start.len() + self.end.len() + self.after.values().map(Vec::len).sum::<usize>()
    }

    /// How many of `a` are placed (markers: positions with one).
    pub fn count(&self, a: &Acc) -> usize {
        if *a == Acc::Marker {
            return self.markers.len();
        }
        let n = |v: &Vec<Acc>| v.iter().filter(|x| *x == a).count();
        n(&self.start) + n(&self.end) + self.after.values().map(n).sum::<usize>()
    }

    /// The kinds placed, each with how many: the built-in ones, one's own by name, then the markers.
    pub fn placed(&self) -> BTreeMap<Acc, usize> {
        let mut out = BTreeMap::new();
        for a in self.start.iter().chain(self.after.values().flatten()).chain(&self.end) {
            *out.entry(a.clone()).or_default() += 1;
        }
        if !self.markers.is_empty() {
            out.insert(Acc::Marker, self.markers.len());
        }
        out
    }

    /// Its Checks warning rows: jumper bars with a position missing, and crossings.
    pub fn warnings(&self) -> usize {
        self.jumper_bars.iter().map(|l| usize::from(!l.missing.is_empty()) + l.crosses.len()).sum::<usize>()
    }

    /// The bars its jumper bars are cut from ([`StripAcc::bar_count`]).
    pub fn bars(&self) -> usize {
        self.bar_count
    }

    /// `2 end stops, 1 end plate, 1 partition, 12 markers, 2 jumper bars (3 bars)`; empty with nothing.
    pub fn summary(&self) -> Vec<Sentence> {
        let mut parts = Vec::new();
        for (a, n) in self.placed() {
            parts.push(a.counted(n));
        }
        if !self.jumper_bars.is_empty() {
            let n = self.jumper_bars.len();
            let b = self.bars();
            let links = if n == 1 { Sentence::new("1 jumper bar") } else { Sentence::new("{n} jumper bars").with("n", n) };
            let bars = if b == 1 { Sentence::new("1 bar") } else { Sentence::new("{n} bars").with("n", b) };
            parts.push(Sentence::new(JUMPER_BARS).with("links", links).with("bars", bars));
        }
        parts
    }
}

/// A strip part's line: the strip's over the project's, field by field ([`PartLine::over`]).
pub fn strip_part(strip: &TerminalStrip, defaults: &StripDefaults, p: &StripPart) -> PartLine {
    let own = strip.parts.get(p).cloned().unwrap_or_default();
    match defaults.parts.get(p) {
        Some(d) => own.over(d),
        None => own,
    }
}

/// The fields of strip part `p` that come from the project ([`PartLine::inherits`]).
pub fn strip_part_inherits(strip: &TerminalStrip, defaults: &StripDefaults, p: &StripPart) -> Vec<PartField> {
    let own = strip.parts.get(p).cloned().unwrap_or_default();
    defaults.parts.get(p).map(|d| own.inherits(d)).unwrap_or_default()
}

/// The bar size strip `strip` uses: its own, else the project's, else [`DEFAULT_BAR`].
pub fn bar_of(strip: &TerminalStrip, defaults: &StripDefaults) -> usize {
    strip.bar_length.or(defaults.bar_length).and_then(|n| usize::try_from(n).ok()).unwrap_or(DEFAULT_BAR)
}

/// The marker card size strip `strip` uses, when it or the project sets one.
pub fn marker_card_of(strip: &TerminalStrip, defaults: &StripDefaults) -> Option<usize> {
    strip.marker_card.or(defaults.marker_card).and_then(|n| usize::try_from(n).ok())
}

/// One accessory part as shown.
#[derive(Debug, Clone)]
struct Part {
    number: Option<String>,
    manufacturer: Option<String>,
    description: Option<String>,
    supplier_part_no: Option<String>,
    supplier: Option<String>,
    datasheet: Option<String>,
    link: Option<String>,
    each: Qty,
    pack_size: ecad_model::objects::bom::PackSizes,
    on_bom: Option<OnBom>,
}

fn shown_part(l: &PartLine) -> Part {
    Part {
        number: l.manufacturer_part_no().map(str::to_string),
        manufacturer: l.manufacturer().map(str::to_string),
        description: l.description.as_ref().map(|d| d.as_str().to_string()),
        supplier_part_no: l.supplier_part_no().map(str::to_string),
        supplier: l.supplier().map(str::to_string),
        datasheet: l.datasheet().map(str::to_string),
        link: l.link().map(str::to_string),
        each: Qty(l.count().0),
        pack_size: l.pack_size.clone(),
        on_bom: l.on_bom,
    }
}

/// Whether an accessory's part names something to buy: a part number, manufacturer, supplier or supplier part number, as for every
/// other part ([`PartLine::is_bought`]).
fn is_bought(p: &Part) -> bool {
    [&p.number, &p.manufacturer, &p.supplier_part_no, &p.supplier].into_iter().any(Option::is_some)
}

/// A strip's accessories on `doc`, from its typed data and its plan rows (label order).
pub(crate) fn strip_acc(doc: &Document, strip: &TerminalStrip, rows: &[BlockRow]) -> StripAcc {
    let defaults = &doc.settings().strips;
    let mut a = StripAcc::default();
    // One entry per position (rows are levels; plan order).
    let mut order: Vec<String> = Vec::with_capacity(rows.len());
    for r in rows {
        if order.last() != Some(&r.label) {
            order.push(r.label.clone());
        }
    }
    let index: BTreeMap<&str, usize> = order.iter().enumerate().map(|(i, l)| (l.as_str(), i)).collect();
    // A position's last row (its PE-ness for end plates) and its levels.
    let mut last_row: BTreeMap<&str, &BlockRow> = BTreeMap::new();
    let mut levels_at: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for r in rows {
        last_row.insert(r.label.as_str(), r);
        levels_at.entry(r.label.as_str()).or_default().insert(r.level);
    }
    // Places.
    let mut last: Option<&str> = None;
    for i in &strip.items {
        match &i.kind {
            StripItemKind::TerminalBlock(b) => {
                if index.contains_key(b.label.as_str()) {
                    last = Some(b.label.as_str());
                    if b.marker {
                        a.markers.insert(b.label.to_string());
                    }
                }
            }
            StripItemKind::Accessory(x) => {
                let place = match last {
                    _ if x.closes => &mut a.end,
                    Some(l) => a.after.entry(l.to_string()).or_default(),
                    None => &mut a.start,
                };
                place.push(Acc::Gap(x.item.clone()));
            }
        }
    }
    let kinds: Vec<Acc> = a.placed().into_keys().filter(|g| *g != Acc::Marker).collect();
    for g in &kinds {
        for p in BTreeSet::from([g.part(false), g.part(true)]) {
            let line = strip_part(strip, defaults, &p);
            // The end plate after a PE position is shown as the plain one's part until it has a number of its own.
            if p == StripPart::EndPlatePe && line.manufacturer_part_no().is_none() {
                continue;
            }
            if let Some(m) = line.manufacturer() {
                a.makers.insert(p.clone(), m.to_string());
            }
            if let Some(pn) = line.manufacturer_part_no() {
                a.parts.insert(p, pn.to_string());
            }
        }
    }
    // Jumper bars, lanes and bars.
    a.bar = bar_of(strip, defaults);
    let jumper_part = strip_part(strip, defaults, &StripPart::JumperBar);
    let partitions: Vec<usize> =
        a.after.iter().filter(|(_, v)| v.contains(&Acc::Gap(GapItem::Partition))).filter_map(|(l, _)| index.get(l.as_str()).copied()).collect();
    let mut rows_at: BTreeMap<(&str, u32), Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        rows_at.entry((r.label.as_str(), r.level)).or_default().push(i);
    }
    let mut lanes: Vec<usize> = Vec::new();
    let mut infos: Vec<JumperBarInfo> = Vec::new();
    let label_of: BTreeMap<ecad_model::StripItemId, &str> =
        if strip.jumper_bars.is_empty() { BTreeMap::new() } else { strip.blocks().map(|(id, b)| (id, b.label.as_str())).collect() };
    for (n, j) in &strip.jumper_bars {
        let p = strip.positions_of(j);
        let ends: Vec<(&str, BarEnd)> = j.ends.iter().filter_map(|e| Some((*label_of.get(&e.item)?, *e))).collect();
        let named: BTreeSet<&str> = ends.iter().map(|(l, _)| *l).collect();
        // A jumper bar runs on one level (positions without it are skipped); a cross-level
        // jumper bar joins levels of one position, written as a range (`1.1-1.3`) or as its points (`1, 1.2, 1.3`).
        let cross = p
            .spans()
            .into_iter()
            .find_map(|sp| match sp {
                jumper_bars::Span::Levels { lo, hi, .. } => Some((lo, hi)),
                jumper_bars::Span::Positions { .. } => None,
            })
            .or_else(|| one_position_levels(&p.spans()));
        let level = if cross.is_some() { None } else { Some(p.level().unwrap_or(1)) };
        let labels: Vec<String> = order
            .iter()
            .filter(|l| named.contains(l.as_str()))
            .filter(|l| match level {
                Some(n) => levels_at.get(l.as_str()).is_some_and(|v| v.contains(&n)),
                None => true,
            })
            .cloned()
            .collect();
        let missing: Vec<String> = ends.iter().map(|(l, _)| *l).filter(|l| !index.contains_key(l)).fold(Vec::new(), |mut v, l| {
            if !v.iter().any(|x| x == l) {
                v.push(l.to_string());
            }
            v
        });
        let idx: Vec<usize> = labels.iter().filter_map(|l| index.get(l.as_str()).copied()).collect();
        let (first, last) = (idx.first().copied().unwrap_or(0), idx.last().copied().unwrap_or(0));
        let span = match (idx.is_empty(), level) {
            (true, _) => 0,
            (false, None) => 1,
            // Positions on that level from the first to the last.
            (false, Some(n)) => {
                order.get(first..=last).map_or(0, |run| run.iter().filter(|l| levels_at.get(l.as_str()).is_some_and(|v| v.contains(&n))).count())
            }
        };
        let crosses = partitions.iter().filter(|i| **i >= first && **i < last).filter_map(|i| order.get(*i).cloned()).collect();
        let part = j.part.as_ref().map_or_else(|| jumper_part.clone(), |own| own.over(&jumper_part));
        infos.push(JumperBarInfo {
            n: *n,
            text: p.text(),
            shown: j.shown,
            labels,
            first,
            last,
            span,
            lane: 0,
            run: 0,
            levels: ends.iter().map(|(_, e)| u32::from(e.level)).collect(),
            ends: ends.iter().flat_map(|(l, e)| rows_at.get(&(*l, u32::from(e.level))).into_iter().flatten().map(|i| (*i, e.clamp))).collect(),
            bars: if cross.is_some() { usize::from(span > 0) } else { span.div_ceil(a.bar) },
            part,
            missing,
            crosses,
            level,
            cross,
        });
    }
    set_lanes(&mut infos);
    // Runs, for the bars bought: greedy by first position, then jumper bar number (stable); a bar that starts where a
    // run's last bar ends meets it in that position (they join there), so it carries that run on; per level.
    let mut by_first: Vec<usize> = (0..infos.len()).collect();
    by_first.sort_by_key(|i| infos.get(*i).map(|l| (l.level, l.first, l.n)));
    let mut lane_level: Option<Option<u32>> = None;
    for i in by_first {
        let Some(l) = infos.get_mut(i) else { continue };
        if l.span == 0 || l.cross.is_some() {
            continue;
        }
        if lane_level != Some(l.level) {
            lanes.clear();
            lane_level = Some(l.level);
        }
        match lanes.iter().position(|end| *end <= l.first) {
            Some(k) => {
                l.run = k;
                if let Some(e) = lanes.get_mut(k) {
                    *e = l.last;
                }
            }
            None => {
                l.run = lanes.len();
                lanes.push(l.last);
            }
        }
    }
    a.jumper_bars = infos;
    // BOM rows: per accessory part, only what is placed.
    let pe_at = |label: Option<&str>| label.and_then(|l| last_row.get(l)).is_some_and(|r| r.pe);
    let mut plates: [usize; 2] = [0, 0];
    let mut count_plates = |items: &[Acc], pe: bool| {
        let n = items.iter().filter(|x| **x == Acc::Gap(GapItem::EndPlate)).count();
        if let Some(slot) = plates.get_mut(usize::from(pe)) {
            *slot += n;
        }
    };
    count_plates(&a.start, false);
    for (l, v) in &a.after {
        count_plates(v, pe_at(Some(l)));
    }
    count_plates(&a.end, rows.last().is_some_and(|r| r.pe));
    let mut bom: Vec<AccBom> = Vec::new();
    let mut no_part = 0usize;
    let push = |bom: &mut Vec<AccBom>, no_part: &mut usize, accessory: StripPart, qty: usize, part: Part, words: Sentence| {
        if qty == 0 {
            return;
        }
        if part.number.is_none() {
            *no_part += qty;
        }
        // A BOM lists what is bought: an accessory whose part names nothing to buy has no row.
        if !is_bought(&part) {
            return;
        }
        bom.push(AccBom {
            accessory,
            described: part.description.is_some(),
            worked: part.description.is_none().then(|| words.clone()),
            description: part.description.unwrap_or_else(|| words.english()),
            manufacturer_part_no: part.number,
            manufacturer: part.manufacturer,
            supplier_part_no: part.supplier_part_no.map(Agreed::All),
            supplier: part.supplier.map(Agreed::All),
            datasheet: part.datasheet.map(Agreed::All),
            link: part.link.map(Agreed::All),
            qty,
            each: part.each,
            pack_size: part.pack_size,
            on_bom: part.on_bom,
        });
    };
    let part = |p: StripPart| shown_part(&strip_part(strip, defaults, &p));
    for acc in &kinds {
        if *acc == Acc::Gap(GapItem::EndPlate) {
            if plates.iter().sum::<usize>() == 0 {
                continue;
            }
            let (plain, pe) = (plates.first().copied().unwrap_or(0), plates.get(1).copied().unwrap_or(0));
            let pe_part = part(StripPart::EndPlatePe);
            let (plain, pe) = if pe_part.number.is_some() { (plain, pe) } else { (plain + pe, 0) };
            push(&mut bom, &mut no_part, StripPart::EndPlate, plain, part(StripPart::EndPlate), Sentence::new("End plate"));
            push(&mut bom, &mut no_part, StripPart::EndPlate, pe, pe_part, Sentence::new("End plate (PE)"));
            continue;
        }
        let n = a.count(acc);
        if n > 0 {
            push(&mut bom, &mut no_part, acc.part(false), n, part(acc.part(false)), acc.description());
        }
    }
    // One marker per level of a marked position.
    let markers: usize = a.markers.iter().map(|l| levels_at.get(l.as_str()).map_or(1, BTreeSet::len)).sum();
    if markers > 0 {
        let p = part(StripPart::Marker);
        match marker_card_of(strip, defaults) {
            _ if !is_bought(&p) => no_part += markers,
            Some(per) if per > 0 => {
                let words = Sentence::new("Marker card \u{d7}{per}").with("per", per);
                push(&mut bom, &mut no_part, StripPart::Marker, markers.div_ceil(per), p, words);
            }
            _ => push(&mut bom, &mut no_part, StripPart::Marker, markers, p, Sentence::new("Marker")),
        }
    }
    // Jumper bars, bought as whole bars per part: links that meet on one level are one run, cut from bars
    // of `a.bar` positions: a run longer than a bar is a row, bought whole; shorter runs and cross-level jumper bars
    // (a piece one position long) are cut from the rows' offcuts, then from new bars ([`bars_for`]).
    // Bars with no part number are one part only where they are bought at one place under one code. Bars listed in
    // different places, or taking another number of the part each, are cut apart.
    type PartKey = (String, String, Option<(Option<String>, Option<String>)>, Option<OnBom>, Qty);
    let mut runs: BTreeMap<(PartKey, Option<u32>, usize), Vec<(usize, usize)>> = BTreeMap::new();
    let mut pieces: BTreeMap<PartKey, usize> = BTreeMap::new();
    let mut shown: BTreeMap<PartKey, Vec<(u32, Part)>> = BTreeMap::new();
    for l in &a.jumper_bars {
        if l.bars == 0 {
            continue;
        }
        let p = shown_part(&l.part);
        let unnumbered = p.number.is_none().then(|| (p.supplier_part_no.clone(), p.supplier.clone()));
        let key = (same_text(p.number.as_deref()), same_text(p.manufacturer.as_deref()), unnumbered, p.on_bom, p.each);
        shown.entry(key.clone()).or_default().push((l.n, p));
        if l.cross.is_some() {
            *pieces.entry(key).or_default() += l.bars;
        } else {
            runs.entry((key, l.level, l.run)).or_default().push((l.first, l.last));
        }
    }
    let mut spans: BTreeMap<PartKey, Vec<usize>> = pieces.into_iter().map(|(key, n)| (key, vec![1; n])).collect();
    for ((key, level, _), mut links) in runs {
        links.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (f, l) in links {
            match merged.last_mut() {
                Some(m) if f <= m.1 => m.1 = m.1.max(l),
                _ => merged.push((f, l)),
            }
        }
        let n = level.unwrap_or(1);
        for (f, l) in merged {
            let span = order.get(f..=l).map_or(0, |run| run.iter().filter(|x| levels_at.get(x.as_str()).is_some_and(|v| v.contains(&n))).count());
            spans.entry(key.clone()).or_default().push(span);
        }
    }
    let mut jumpers: Vec<AccBom> = Vec::new();
    a.bar_count = 0;
    for (key, of) in shown {
        let Some((_, part)) = of.first().cloned() else { continue };
        let qty = bars_for(spans.get(&key).map_or(&[][..], Vec::as_slice), a.bar);
        if qty == 0 {
            continue;
        }
        a.bar_count += qty;
        let bought = is_bought(&part);
        if part.number.is_none() {
            no_part += qty;
        }
        if !bought {
            continue;
        }
        // Each bar's own supplier and code are said when they differ.
        let said = |v: fn(&Part) -> Option<&str>, name: FieldId| Agreed::of(of.iter().map(|(n, p)| (v(p), format!("jumper bar {n}"))), name.label());
        let web = |v: fn(&Part) -> Option<&str>, name: &str| {
            Agreed::of(of.iter().filter(|(_, p)| v(p).is_some()).map(|(n, p)| (v(p), format!("jumper bar {n}"))), name)
        };
        let mut pack_size = ecad_model::objects::bom::PackSizes::default();
        for (_, p) in &of {
            pack_size.add(&p.pack_size);
        }
        let words = Sentence::new("Jumper bar \u{d7}{positions}").with("positions", a.bar);
        jumpers.push(AccBom {
            accessory: StripPart::JumperBar,
            described: part.description.is_some(),
            worked: part.description.is_none().then(|| words.clone()),
            description: part.description.unwrap_or_else(|| words.english()),
            manufacturer_part_no: part.number,
            manufacturer: part.manufacturer,
            supplier_part_no: said(|p| p.supplier_part_no.as_deref(), FieldId::PartOrderCode),
            supplier: said(|p| p.supplier.as_deref(), FieldId::PartSupplier),
            datasheet: web(|p| p.datasheet.as_deref(), DATASHEET),
            link: web(|p| p.link.as_deref(), LINK),
            qty,
            each: part.each,
            pack_size,
            on_bom: part.on_bom,
        });
    }
    bom.extend(jumpers);
    a.bom = bom;
    a.no_part = no_part;
    a
}

/// Give each jumper bar its lane: by first plan row, then number, on the first lane whose last bar ends before it, or
/// ends on the very terminal and clamp it starts on (they join there, so they read as one line).
fn set_lanes(infos: &mut [JumperBarInfo]) {
    let mut by_first: Vec<usize> = (0..infos.len()).collect();
    by_first.sort_by_key(|i| infos.get(*i).map(|l| (l.rows(), l.n)).map(|(rows, n)| (rows.map(|r| r.0), n)));
    // Each lane's last end.
    let mut lanes: Vec<(usize, u8)> = Vec::new();
    for i in by_first {
        let Some(l) = infos.get_mut(i) else { continue };
        let (Some(first), Some(last)) = (l.ends.first().copied(), l.ends.last().copied()) else { continue };
        match lanes.iter_mut().enumerate().find(|(_, end)| end.0 < first.0 || **end == first) {
            Some((k, end)) => {
                l.lane = k;
                *end = last;
            }
            None => {
                l.lane = lanes.len();
                lanes.push(last);
            }
        }
    }
}

/// The lowest and highest level a jumper bar written as points of one position joins (`1, 1.2, 1.3`: 1 and 3): a
/// cross-level jumper bar as its range form (`1.1-1.3`) is. `None` when its items name more than one position, a
/// range, or one level only.
fn one_position_levels(spans: &[jumper_bars::Span]) -> Option<(u32, u32)> {
    let mut at: Option<&str> = None;
    let (mut lo, mut hi) = (u32::MAX, 0);
    for sp in spans {
        let jumper_bars::Span::Positions { a, b, level, .. } = sp else { return None };
        if a != b || at.is_some_and(|p| p != a.as_str()) {
            return None;
        }
        at = Some(a.as_str());
        (lo, hi) = (lo.min(*level), hi.max(*level));
    }
    (at.is_some() && lo < hi).then_some((lo, hi))
}

/// How many bars of `bar` positions the runs `spans` (positions each) are cut from. A row (a run longer than a bar) is
/// bought as whole bars of its own, `ceil(span / bar)`, and its offcut stays with it: two rows' offcuts never share a
/// bar, and a row that fills its bars exactly has none. The pieces (runs of a bar or less) are cut from the rows'
/// offcuts first, then from as few new bars as hold them (largest first, each onto the first bar with room).
fn bars_for(spans: &[usize], bar: usize) -> usize {
    let bar = bar.max(1);
    let mut whole = 0;
    let mut room: Vec<usize> = Vec::new();
    let mut pieces: Vec<usize> = Vec::new();
    for &s in spans {
        if s > bar {
            let n = s.div_ceil(bar);
            whole += n;
            room.push(n * bar - s);
        } else if s > 0 {
            pieces.push(s);
        }
    }
    pieces.sort_unstable_by(|a, b| b.cmp(a));
    let mut new = 0;
    for p in pieces {
        match room.iter_mut().find(|left| **left >= p) {
            Some(left) => *left -= p,
            None => {
                new += 1;
                room.push(bar - p);
            }
        }
    }
    whole + new
}

// ---------------------------------------------------------------- renumbering

/// What relabelling a strip's terminals by `ops` (a renumber plan: `RemoveConnectionPoint` + `AddConnectionPoint` of one
/// ID) takes with it: the ops that keep its part lines' `for` lists on their terminals, and the preview lines of those
/// and of what its list of items moves by itself ([`items::follow`]).
///
/// # Errors
/// A part line that does not read.
pub(crate) fn follow_ops(doc: &Document, ops: &[Op]) -> Result<(Vec<Op>, Vec<String>), CmdError> {
    // The part-line rules read numbered keys: planned on the strips written out so, read back into accessories.
    let strips: Vec<DeviceId> = relabels(ops).into_keys().collect();
    let keyed = crate::reports::accessories::keyed(doc, Some(&strips));
    let (for_ops, for_lines) = crate::reports::bom::renumber_for_ops(&keyed, ops);
    let follow = crate::reports::accessories::fold(&keyed, for_ops)?;
    let mut lines = Vec::new();
    for (c, was, now) in items::relabelled(doc, ops) {
        lines.extend(items::change_lines(&crate::devices::tags::tag_words(doc, c), &was, &now, "now drawn by a renumbered terminal"));
    }
    lines.extend(for_lines);
    Ok((follow, lines))
}

/// The labels a renumber plan `ops` (`RemoveConnectionPoint` + `AddConnectionPoint` of one ID) changes, per
/// component: old label → new label.
pub fn relabels(ops: &[Op]) -> BTreeMap<DeviceId, BTreeMap<String, String>> {
    let mut removed: BTreeMap<ecad_model::ConnectionPointId, (DeviceId, Option<String>)> = BTreeMap::new();
    let mut maps: BTreeMap<DeviceId, BTreeMap<String, String>> = BTreeMap::new();
    for op in ops {
        match op {
            Op::RemoveConnectionPoint { id, connection_point } => {
                if let Some(c) = connection_point.device() {
                    removed.insert(*id, (c, connection_point.label.as_ref().map(ToString::to_string)));
                }
            }
            Op::AddConnectionPoint { id, connection_point } => {
                if let Some((c, Some(old))) = removed.get(id)
                    && Some(*c) == connection_point.device()
                    && let Some(new) = &connection_point.label
                    && old.as_str() != new.as_str()
                {
                    maps.entry(*c).or_default().insert(old.clone(), new.to_string());
                }
            }
            _ => {}
        }
    }
    maps
}
