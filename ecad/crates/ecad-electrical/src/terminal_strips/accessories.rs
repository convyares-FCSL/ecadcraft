//! Terminal strip accessories and jumper bars: end stops, end plates, partitions, strip labels and markers placed by
//! the user, jumper bars (jumpers) owned by the strip, and their part data. All of it is the strip's typed data
//! ([`ecad_model::objects::devices::TerminalStrip`]); this module reads and checks it and derives a strip's places,
//! jumper bars, BOM rows and checks.
//!
//! # Semantics
//! - Places: `accessories.start`, `.end` and `.after` hold gap items (end stop, end plate, partition, strip label);
//!   `.markers` holds the positions with a marker; at most [`MAX_ITEMS`] items a place. Nothing is placed by a rule.
//! - Part data: each [`StripPart`]'s part is the strip's over the project's ([`PartLine::over`]: each blank field takes
//!   the project's); a jumper bar's own part is over that. Bars per jumper bar `ceil(span / bar)`, bar from the
//!   strip's `bar_length`, else the project's, else [`DEFAULT_BAR`]. Bars bought per part: each row (a run longer
//!   than a bar) whole, the shorter pieces cut from the rows' offcuts and then from new bars.
//! - Nothing here refuses because of a check; orphans and crossings are Checks rows.
//!
//! This module excludes drawing (`jumper_bar_lines`) and commands (`ecad_engine::terminal_strips::commands`).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars::{self, Positions};
use ecad_model::objects::devices::{GapItem, PositionLabel, StripDefaults, StripPart, TerminalStrip};
use ecad_model::objects::parts::{PartField, PartLine};
use ecad_model::{DeviceId, Document, Op};

use crate::CmdError;
use crate::terminal_strips::strip_model::BlockRow;

/// Most items one place holds.
pub const MAX_ITEMS: usize = ecad_model::objects::devices::MAX_PLACE_ITEMS;
/// Most characters of a position label.
pub const MAX_LABEL_CHARS: usize = 16;
/// The jumper bar size when neither the strip nor the project sets one.
pub const DEFAULT_BAR: usize = 10;

/// An accessory placed on a strip; written as its word ([`Acc::key`]: `end_stop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Acc {
    EndStop,
    EndPlate,
    Partition,
    StripLabel,
    Marker,
}

impl Acc {
    pub const GAP: [Acc; 4] = [Acc::EndStop, Acc::EndPlate, Acc::Partition, Acc::StripLabel];
    pub const ALL: [Acc; 5] = [Acc::EndStop, Acc::EndPlate, Acc::Partition, Acc::StripLabel, Acc::Marker];

    /// In JSON: `end_stop`.
    pub fn key(self) -> &'static str {
        match self {
            Acc::EndStop => "end_stop",
            Acc::EndPlate => "end_plate",
            Acc::Partition => "partition",
            Acc::StripLabel => "strip_label",
            Acc::Marker => "marker",
        }
    }

    /// In words: `end stop`.
    pub fn words(self) -> &'static str {
        match self {
            Acc::EndStop => "end stop",
            Acc::EndPlate => "end plate",
            Acc::Partition => "partition",
            Acc::StripLabel => "strip label",
            Acc::Marker => "marker",
        }
    }

    /// The BOM description when none is given.
    pub fn description(self) -> &'static str {
        match self {
            Acc::EndStop => "End stop",
            Acc::EndPlate => "End plate",
            Acc::Partition => "Partition plate",
            Acc::StripLabel => "Strip label",
            Acc::Marker => "Marker",
        }
    }

    /// The mark in a plan's Terminal cell (as text).
    pub fn mark(self) -> &'static str {
        match self {
            Acc::EndStop => "\u{2016}",
            Acc::EndPlate => "\u{2502}",
            Acc::Partition => "\u{2501}",
            Acc::StripLabel => "\u{25a1}",
            Acc::Marker => "\u{25ad}",
        }
    }

    /// Read one word (case-insensitive, spaces and `-` as `_`).
    pub fn parse(word: &str) -> Option<Acc> {
        let w: String = word.trim().to_ascii_lowercase().chars().map(|c| if c == ' ' || c == '-' { '_' } else { c }).collect();
        Acc::ALL.into_iter().find(|a| a.key() == w)
    }

    /// The gap item it is, when it goes in a gap.
    pub fn gap(self) -> Option<GapItem> {
        match self {
            Acc::EndStop => Some(GapItem::EndStop),
            Acc::EndPlate => Some(GapItem::EndPlate),
            Acc::Partition => Some(GapItem::Partition),
            Acc::StripLabel => Some(GapItem::StripLabel),
            Acc::Marker => None,
        }
    }

    /// The accessory a stored gap item is.
    pub fn of_gap(g: GapItem) -> Acc {
        match g {
            GapItem::EndStop => Acc::EndStop,
            GapItem::EndPlate => Acc::EndPlate,
            GapItem::Partition => Acc::Partition,
            GapItem::StripLabel => Acc::StripLabel,
        }
    }

    /// The part it is bought as (`pe`: an end plate after a PE position).
    pub fn part(self, pe: bool) -> StripPart {
        match self.gap() {
            Some(g) => StripPart::of_gap(g, pe),
            None => StripPart::Marker,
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

    /// The items `strip` holds at this place (a marked position: one marker).
    pub fn items(&self, strip: &TerminalStrip) -> Vec<Acc> {
        let a = &strip.accessories;
        let gaps = |v: Option<&Vec<GapItem>>| v.map(|v| v.iter().copied().map(Acc::of_gap).collect()).unwrap_or_default();
        match self {
            Spot::Start => gaps(Some(&a.start)),
            Spot::End => gaps(Some(&a.end)),
            Spot::After(l) => gaps(a.after.iter().find(|(k, _)| k.as_str() == l).map(|(_, v)| v)),
            Spot::On(l) => {
                if a.markers.iter().any(|k| k.as_str() == l) {
                    vec![Acc::Marker]
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// `strip` with `items` at this place (empty: none).
    ///
    /// # Errors
    /// A label that is not a position label.
    pub fn put(&self, strip: &mut TerminalStrip, items: &[Acc]) -> Result<(), CmdError> {
        let gaps: Vec<GapItem> = items.iter().filter_map(|a| a.gap()).collect();
        let label = |l: &str| PositionLabel::new(l).map_err(|_| label_refusal(l));
        let a = &mut strip.accessories;
        match self {
            Spot::Start => a.start = gaps,
            Spot::End => a.end = gaps,
            Spot::After(l) => {
                let l = label(l)?;
                if gaps.is_empty() {
                    a.after.remove(&l);
                } else {
                    a.after.insert(l, gaps);
                }
            }
            Spot::On(l) => {
                let l = label(l)?;
                if items.contains(&Acc::Marker) {
                    a.markers.insert(l);
                } else {
                    a.markers.remove(&l);
                }
            }
        }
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
    if text.chars().count() > MAX_ITEMS * 16 {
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
                return Err(CmdError::refused("A marker goes on a position, not in a gap. Write end_stop, end_plate, partition or strip_label."));
            }
            (Some(a), true) => {
                return Err(CmdError::refused(format!("{} goes in a gap, not on a position. Only marker goes on a position.", a.description())));
            }
            (Some(a), false) => out.push(a),
            (None, false) => {
                return Err(CmdError::refused(format!("\"{}\" is not an accessory. Write end_stop, end_plate, partition or strip_label.", shown(w))));
            }
            (None, true) => return Err(CmdError::refused(format!("\"{}\" is not an accessory. Only marker goes on a position.", shown(w)))),
        }
    }
    Ok(out)
}

/// Every position label of strip `c` in plan order: drawn labels and the offer's positions.
pub fn positions(doc: &Document, c: DeviceId) -> Vec<String> {
    let mut labels: BTreeSet<String> = crate::terminal_strips::drawn_connection_points(doc, c)
        .into_iter()
        .map(|(t, _, _)| crate::terminal_strips::terminal_blocks::position_label(doc, t))
        .collect();
    if let Some(o) = crate::terminal_strips::offer_of(doc, c) {
        labels.extend((1..=o.positions).map(|n| n.to_string()));
    }
    jumper_bars::plan_order(labels)
}

/// A jumper bar's canonical text: runs of consecutive positions become ranges (`1, 2, 3, 4` → `1-4`) when every
/// label it names is a position of the strip, else as written.
///
/// # Errors
/// Fewer than 2 positions.
pub fn jumper_bar_text(p: &Positions, order: &[String]) -> Result<String, CmdError> {
    // A cross-level jumper bar joins levels of one position (`1.1-1.3`).
    if p.crosses_levels() {
        return Ok(p.text());
    }
    let sel = p.select(order);
    let missing = p.missing(order);
    if sel.len() + missing.len() < 2 {
        return Err(CmdError::refused("A jumper bar joins at least 2 positions. Write positions like 1-4 or 7, 9, 11."));
    }
    // A jumper bar on one level keeps its level (`1.2-8.2`); one whose items name different levels stays as written.
    Ok(match (missing.is_empty(), p.level(), p.point()) {
        (true, Some(n), Some(pt)) => crate::terminal_strips::terminal_blocks::jumper_bar_text(&sel, order, n, pt),
        _ => p.text(),
    })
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
    pub fn part_number(&self) -> Option<String> {
        self.part.part_number().map(str::to_string)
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

/// One accessory BOM row of a strip.
#[derive(Debug, Clone, PartialEq)]
pub struct AccBom {
    /// `end_stop`, `end_plate`, `partition`, `strip_label`, `marker`, `jumper`.
    pub accessory: &'static str,
    pub description: String,
    /// Whether `description` is the part's own words, not a default.
    pub described: bool,
    pub part_number: Option<String>,
    pub maker: Option<String>,
    pub article_number: Option<String>,
    pub supplier: Option<String>,
    pub qty: usize,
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
    /// Places whose label names no position: (place, items).
    pub orphans: Vec<(Spot, Vec<Acc>)>,
    pub jumper_bars: Vec<JumperBarInfo>,
    pub bom: Vec<AccBom>,
    /// Placed items with no part number (a `required-blank` row, `strip.accessory_part_number`).
    pub no_part: usize,
    /// Project registry keys this strip reads because it has no value of its own (the `inherits` index: level
    /// labels and type descriptions).
    pub inherits: BTreeSet<String>,
    /// Bar size in use.
    pub bar: usize,
    /// The bars its jumper bars are cut from: links meeting in a lane are one run, runs cut from whole bars.
    pub bar_count: usize,
    /// The part number each placed gap item shows (`end_plate_pe` when an end plate follows a PE
    /// position and that part is known).
    pub parts: BTreeMap<StripPart, String>,
    /// The maker each placed gap item shows.
    pub makers: BTreeMap<StripPart, String>,
}

impl StripAcc {
    /// The part number of a gap row: `acc` in a gap, `pe_before` when the position before it is
    /// PE.
    pub(crate) fn gap_part(&self, acc: Acc, pe_before: bool) -> Option<&String> {
        if acc == Acc::EndPlate
            && pe_before
            && let Some(p) = self.parts.get(&StripPart::EndPlatePe)
        {
            return Some(p);
        }
        self.parts.get(&acc.part(false))
    }

    /// The manufacturer of a gap row's part ([`StripAcc::gap_part`]), when one is given.
    pub(crate) fn gap_maker(&self, acc: Acc, pe_before: bool) -> Option<&String> {
        let pe = acc == Acc::EndPlate && pe_before && self.parts.contains_key(&StripPart::EndPlatePe);
        self.makers.get(&if pe { StripPart::EndPlatePe } else { acc.part(false) })
    }

    /// How many gap rows the plan shows.
    pub fn gap_rows(&self) -> usize {
        self.start.len() + self.end.len() + self.after.values().map(Vec::len).sum::<usize>()
    }

    /// How many of `a` are placed (markers: positions with one).
    pub fn count(&self, a: Acc) -> usize {
        if a == Acc::Marker {
            return self.markers.len();
        }
        let n = |v: &Vec<Acc>| v.iter().filter(|x| **x == a).count();
        n(&self.start) + n(&self.end) + self.after.values().map(n).sum::<usize>()
    }

    /// Its Checks warning rows: orphans, jumper bar orphans, crossings.
    pub fn warnings(&self) -> usize {
        self.orphans.len() + self.jumper_bars.iter().map(|l| usize::from(!l.missing.is_empty()) + l.crosses.len()).sum::<usize>()
    }

    /// The bars its jumper bars are cut from ([`StripAcc::bar_count`]).
    pub fn bars(&self) -> usize {
        self.bar_count
    }

    /// `2 end stops, 1 end plate, 1 partition, 12 markers, 2 jumper bars (3 bars)`; empty with nothing.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        for a in Acc::ALL {
            let n = self.count(a);
            if n > 0 {
                parts.push(format!("{n} {}{}", a.words(), if n == 1 { "" } else { "s" }));
            }
        }
        if !self.jumper_bars.is_empty() {
            let n = self.jumper_bars.len();
            let b = self.bars();
            parts.push(format!("{n} jumper bar{} ({b} bar{})", if n == 1 { "" } else { "s" }, if b == 1 { "" } else { "s" }));
        }
        parts.join(", ")
    }
}

/// A strip part's line: the strip's over the project's, field by field ([`PartLine::over`]).
pub fn strip_part(strip: &TerminalStrip, defaults: &StripDefaults, p: StripPart) -> PartLine {
    let own = strip.parts.get(&p).cloned().unwrap_or_default();
    match defaults.parts.get(&p) {
        Some(d) => own.over(d),
        None => own,
    }
}

/// The fields of strip part `p` that come from the project ([`PartLine::inherits`]).
pub fn strip_part_inherits(strip: &TerminalStrip, defaults: &StripDefaults, p: StripPart) -> Vec<PartField> {
    let own = strip.parts.get(&p).cloned().unwrap_or_default();
    defaults.parts.get(&p).map(|d| own.inherits(d)).unwrap_or_default()
}

/// The bar size strip `strip` uses: its own, else the project's, else [`DEFAULT_BAR`].
pub fn bar_of(strip: &TerminalStrip, defaults: &StripDefaults) -> usize {
    strip.bar_length.or(defaults.bar_length).and_then(|n| usize::try_from(n).ok()).unwrap_or(DEFAULT_BAR)
}

/// The marker card size strip `strip` uses, when it or the project sets one.
pub fn marker_card_of(strip: &TerminalStrip, defaults: &StripDefaults) -> Option<usize> {
    strip.marker_card.or(defaults.marker_card).and_then(|n| usize::try_from(n).ok())
}

/// One accessory part as shown: part number, maker, description, article number.
/// Part number, maker, description, order code, supplier.
type Part = (Option<String>, Option<String>, Option<String>, Option<String>, Option<String>);

fn shown_part(l: &PartLine) -> Part {
    (
        l.part_number().map(str::to_string),
        l.maker().map(str::to_string),
        l.description.as_ref().map(|d| d.as_str().to_string()),
        l.order_code().map(str::to_string),
        l.supplier().map(str::to_string),
    )
}

/// Whether an accessory's part names something to buy: a part number, manufacturer, supplier or order code, as for every
/// other part ([`PartLine::is_bought`]).
fn is_bought((part_number, maker, _, order_code, supplier): &Part) -> bool {
    [part_number, maker, order_code, supplier].into_iter().any(Option::is_some)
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
    let gaps = |v: &Vec<GapItem>| -> Vec<Acc> { v.iter().copied().map(Acc::of_gap).collect() };
    a.start = gaps(&strip.accessories.start);
    a.end = gaps(&strip.accessories.end);
    for (l, v) in &strip.accessories.after {
        if index.contains_key(l.as_str()) {
            a.after.insert(l.to_string(), gaps(v));
        } else {
            a.orphans.push((Spot::After(l.to_string()), gaps(v)));
        }
    }
    for l in &strip.accessories.markers {
        if index.contains_key(l.as_str()) {
            a.markers.insert(l.to_string());
        } else {
            a.orphans.push((Spot::On(l.to_string()), vec![Acc::Marker]));
        }
    }
    for g in Acc::GAP {
        if a.count(g) > 0 {
            let line = strip_part(strip, defaults, g.part(false));
            if let Some(pn) = line.part_number() {
                a.parts.insert(g.part(false), pn.to_string());
            }
            if let Some(m) = line.maker() {
                a.makers.insert(g.part(false), m.to_string());
            }
            if g == Acc::EndPlate
                && let line = strip_part(strip, defaults, StripPart::EndPlatePe)
                && let Some(pn) = line.part_number()
            {
                a.parts.insert(StripPart::EndPlatePe, pn.to_string());
                if let Some(m) = line.maker() {
                    a.makers.insert(StripPart::EndPlatePe, m.to_string());
                }
            }
        }
    }
    // Jumper bars, lanes and bars.
    a.bar = bar_of(strip, defaults);
    let jumper_part = strip_part(strip, defaults, StripPart::Jumper);
    let partitions: Vec<usize> =
        a.after.iter().filter(|(_, v)| v.contains(&Acc::Partition)).filter_map(|(l, _)| index.get(l.as_str()).copied()).collect();
    let mut rows_at: BTreeMap<(&str, u32), Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        rows_at.entry((r.label.as_str(), r.level)).or_default().push(i);
    }
    let mut lanes: Vec<usize> = Vec::new();
    let mut infos: Vec<JumperBarInfo> = Vec::new();
    let keys: Vec<Vec<(u8, u128, String)>> =
        if strip.jumper_bars.is_empty() { Vec::new() } else { order.iter().map(|l| jumper_bars::natural_key(l)).collect() };
    for (n, j) in &strip.jumper_bars {
        let p = &j.positions;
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
        let labels: Vec<String> = p
            .select_keyed(&order, &keys)
            .into_iter()
            .filter(|l| match level {
                Some(n) => levels_at.get(l.as_str()).is_some_and(|v| v.contains(&n)),
                None => true,
            })
            .cloned()
            .collect();
        let missing = p.missing(&order);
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
            labels,
            first,
            last,
            span,
            lane: 0,
            run: 0,
            levels: p
                .spans()
                .iter()
                .flat_map(|sp| match sp {
                    jumper_bars::Span::Levels { lo, hi, .. } => *lo..=*hi,
                    jumper_bars::Span::Positions { level, .. } => *level..=*level,
                })
                .collect(),
            ends: ends_of(p, &order, &keys, &rows_at),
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
        let n = items.iter().filter(|x| **x == Acc::EndPlate).count();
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
    let push = |bom: &mut Vec<AccBom>, no_part: &mut usize, accessory: &'static str, qty: usize, part: Part, words: &str| {
        if qty == 0 {
            return;
        }
        if part.0.is_none() {
            *no_part += qty;
        }
        // A BOM lists what is bought: an accessory whose part names nothing to buy has no row.
        if !is_bought(&part) {
            return;
        }
        bom.push(AccBom {
            accessory,
            described: part.2.is_some(),
            description: part.2.unwrap_or_else(|| words.to_string()),
            part_number: part.0,
            maker: part.1,
            article_number: part.3,
            supplier: part.4,
            qty,
        });
    };
    let part = |p: StripPart| shown_part(&strip_part(strip, defaults, p));
    for acc in [Acc::EndStop, Acc::EndPlate, Acc::Partition, Acc::StripLabel] {
        if acc == Acc::EndPlate {
            if plates.iter().sum::<usize>() == 0 {
                continue;
            }
            let (plain, pe) = (plates.first().copied().unwrap_or(0), plates.get(1).copied().unwrap_or(0));
            let pe_part = part(StripPart::EndPlatePe);
            let (plain, pe) = if pe_part.0.is_some() { (plain, pe) } else { (plain + pe, 0) };
            push(&mut bom, &mut no_part, "end_plate", plain, part(StripPart::EndPlate), "End plate");
            push(&mut bom, &mut no_part, "end_plate", pe, pe_part, "End plate (PE)");
            continue;
        }
        let n = a.count(acc);
        if n > 0 {
            push(&mut bom, &mut no_part, acc.key(), n, part(acc.part(false)), acc.description());
        }
    }
    // One marker per level of a marked position.
    let markers: usize = a.markers.iter().map(|l| levels_at.get(l.as_str()).map_or(1, BTreeSet::len)).sum();
    if markers > 0 {
        let p = part(StripPart::Marker);
        match marker_card_of(strip, defaults) {
            _ if !is_bought(&p) => no_part += markers,
            Some(per) if per > 0 => {
                let words = format!("Marker card \u{d7}{per}");
                push(&mut bom, &mut no_part, "marker", markers.div_ceil(per), p, &words);
            }
            _ => push(&mut bom, &mut no_part, "marker", markers, p, "Marker"),
        }
    }
    // Jumper bars, bought as whole bars per part: links that meet on one level are one run, cut from bars
    // of `a.bar` positions: a run longer than a bar is a row, bought whole; shorter runs and cross-level jumper bars
    // (a piece one position long) are cut from the rows' offcuts, then from new bars ([`bars_for`]).
    // Bars with no part number are one part only where they are bought at one place under one code.
    type PartKey = (Option<String>, Option<String>, Option<(Option<String>, Option<String>)>);
    let mut runs: BTreeMap<(PartKey, Option<u32>, usize), Vec<(usize, usize)>> = BTreeMap::new();
    let mut pieces: BTreeMap<PartKey, usize> = BTreeMap::new();
    let mut shown: BTreeMap<PartKey, Part> = BTreeMap::new();
    for l in &a.jumper_bars {
        if l.bars == 0 {
            continue;
        }
        let p = shown_part(&l.part);
        let key = (p.0.clone(), p.1.clone(), p.0.is_none().then(|| (p.3.clone(), p.4.clone())));
        shown.entry(key.clone()).or_insert(p);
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
    for (key, part) in shown {
        let qty = bars_for(spans.get(&key).map_or(&[][..], Vec::as_slice), a.bar);
        if qty == 0 {
            continue;
        }
        a.bar_count += qty;
        let bought = is_bought(&part);
        let (pn, mk, ds, ar, shop) = part;
        if pn.is_none() {
            no_part += qty;
        }
        if !bought {
            continue;
        }
        jumpers.push(AccBom {
            accessory: "jumper",
            described: ds.is_some(),
            description: ds.unwrap_or_else(|| format!("Jumper bar \u{d7}{}", a.bar)),
            part_number: pn,
            maker: mk,
            article_number: ar,
            supplier: shop,
            qty,
        });
    }
    bom.extend(jumpers);
    a.bom = bom;
    a.no_part = no_part;
    a
}

/// The ends jumper bar `p` joins on a strip whose positions are `order` (natural keys `keys`) and whose plan rows are at
/// `rows_at` by position and level: each a plan row and the clamp named on it.
fn ends_of(
    p: &jumper_bars::Positions, order: &[String], keys: &[Vec<(u8, u128, String)>], rows_at: &BTreeMap<(&str, u32), Vec<usize>>,
) -> BTreeSet<(usize, u8)> {
    let mut ends = BTreeSet::new();
    let mut add = |label: &str, level: u32, clamp: u8| {
        ends.extend(rows_at.get(&(label, level)).into_iter().flatten().map(|i| (*i, clamp)));
    };
    for (item, span) in p.0.iter().zip(p.spans()) {
        match span {
            jumper_bars::Span::Levels { position, lo, hi } => (lo..=hi).for_each(|n| add(&position, n, 1)),
            jumper_bars::Span::Positions { a, b, level, point } if a == b => add(&a, level, point.unwrap_or(1)),
            jumper_bars::Span::Positions { level, point, .. } => {
                for l in jumper_bars::Positions(vec![item.clone()]).select_keyed(order, keys) {
                    add(l, level, point.unwrap_or(1));
                }
            }
        }
    }
    ends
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

/// The ops that keep a strip's position-keyed data (accessories, level labels, fuse ratings, own numbering) and its
/// jumper bars on their terminals when `ops` (a renumber plan: `RemoveConnectionPoint` + `AddConnectionPoint` of one
/// ID) relabel them, and the preview lines (`-X01: partition after 4 → after 6`, `-X01: jumper bar 1-4 → 3-6`): one
/// `ModifyDevice` per strip. Moves are worked out on the end state, so `4 ↔ 5` swaps cleanly; data on labels no
/// terminal had stays.
pub(crate) fn renumber_ops(doc: &Document, ops: &[Op]) -> (Vec<Op>, Vec<String>) {
    let maps = relabels(ops);
    let mut out = Vec::new();
    let mut lines = Vec::new();
    for (c, map) in maps {
        // The strip as the plan leaves it (a renumber may retag it in the same plan).
        let planned = ops.iter().rev().find_map(|o| match o {
            Op::ModifyDevice { id, after, .. } if *id == c => Some(after),
            _ => None,
        });
        // Spare positions a relabelled terminal now takes: a jumper bar naming one would silently join that terminal's
        // net, so the position leaves the jumper bar.
        let drawn_before: BTreeSet<String> = crate::terminal_strips::drawn_connection_points(doc, c)
            .into_iter()
            .map(|(t, _, _)| crate::terminal_strips::terminal_blocks::position_label(doc, t))
            .collect();
        let gone = map.values().filter(|l| !drawn_before.contains(*l)).cloned().collect();
        let moves = Moves { map, gone, why: "now drawn by a renumbered terminal", added: None };
        renumber_strip(doc, c, planned.or(doc.devices().get(&c)), &moves, &mut out, &mut lines);
    }
    (out, lines)
}

/// The ops that keep everything a strip holds by position on its terminals when `ops` relabel them: its part lines'
/// `for` lists, then what [`renumber_ops`] moves, on the strip as `ops` and the part lines leave it. With the preview
/// lines.
///
/// # Errors
/// A part line that does not read.
pub(crate) fn follow_ops(doc: &Document, ops: &[Op]) -> Result<(Vec<Op>, Vec<String>), CmdError> {
    // The part-line rules read numbered keys: planned on the keyed copy, read back into accessories.
    let strips: Vec<DeviceId> = relabels(ops).into_keys().collect();
    let scratch = crate::reports::accessories::keyed(doc, Some(&strips));
    let (for_ops, for_lines) = crate::reports::bom::renumber_for_ops(&scratch, ops);
    let mut follow = crate::reports::accessories::fold(doc, &scratch, for_ops)?;
    let planned: Vec<Op> = ops.iter().chain(&follow).cloned().collect();
    let (moved, mut lines) = renumber_ops(doc, &planned);
    follow.extend(moved);
    lines.extend(for_lines);
    Ok((follow, lines))
}

/// How one edit moves a strip's positions.
#[derive(Debug, Clone, Default)]
pub(crate) struct Moves {
    /// Old label → new label.
    pub map: BTreeMap<String, String>,
    /// The positions (by old label) that leave the jumper bars naming them.
    pub gone: BTreeSet<String>,
    /// Why they leave, in words.
    pub why: &'static str,
    /// A position the edit makes (its new label): a jumper bar running past it does not join it.
    pub added: Option<String>,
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

/// The preview lines of what [`TerminalStrip::relabelled`] moves from `was` to `now`.
fn moved_lines(tag: &str, was: &TerminalStrip, map: &BTreeMap<String, String>, lines: &mut Vec<String>) {
    let valid = |l: &str| map.get(l).filter(|n| PositionLabel::new(n).is_ok());
    for (l, items) in &was.accessories.after {
        if let Some(n) = valid(l.as_str()) {
            let words: Vec<&str> = items.iter().map(|g| Acc::of_gap(*g).words()).collect();
            lines.push(format!("{tag}: {} after {l} \u{2192} after {n}", words.join(", ")));
        }
    }
    for l in &was.accessories.markers {
        if let Some(n) = valid(l.as_str()) {
            lines.push(format!("{tag}: marker on {l} \u{2192} on {n}"));
        }
    }
    for l in was.level_labels.keys() {
        if let Some(n) = valid(l.as_str()) {
            lines.push(format!("{tag}: level labels of {l} \u{2192} {n}"));
        }
    }
    for l in was.fuses.keys() {
        match map.get(l.as_str()) {
            Some(n) if PositionLabel::new(n).is_ok() => lines.push(format!("{tag}: rating of {l} \u{2192} {n}")),
            Some(n) => {
                let shown: String = n.chars().take(MAX_LABEL_CHARS).collect();
                lines.push(format!("{tag}: rating of {l} stays: {shown} is no position label"));
            }
            None => {}
        }
    }
    let after: BTreeMap<&str, usize> = was.accessories.after.keys().filter_map(|l| valid(l.as_str())).fold(BTreeMap::new(), |mut m, n| {
        *m.entry(n.as_str()).or_default() += 1;
        m
    });
    for (n, k) in after {
        if k > 1 || was.accessories.after.keys().any(|l| l.as_str() == n && !map.contains_key(n)) {
            let now = was.relabelled(map);
            let merged: Vec<&str> = now
                .accessories
                .after
                .iter()
                .find(|(l, _)| l.as_str() == n)
                .map(|(_, v)| v.iter().map(|g| Acc::of_gap(*g).key()).collect())
                .unwrap_or_default();
            lines.push(format!("{tag}: the places after {n} joined into {}", merged.join(",")));
        }
    }
}

/// One strip's part of [`renumber_ops`]: `base` is the strip as the plan leaves it, `moves` how its positions move.
pub(crate) fn renumber_strip(
    doc: &Document, c: DeviceId, base: Option<&ecad_model::Device>, moves: &Moves, out: &mut Vec<Op>, lines: &mut Vec<String>,
) {
    let (map, taken, why) = (&moves.map, &moves.gone, moves.why);
    let Some(d) = base else { return };
    let ecad_model::DeviceType::TerminalStrip(was) = &d.device_type else { return };
    let tag = crate::devices::tags::tag_words(doc, c);
    moved_lines(&tag, was, map, lines);
    let mut strip = was.relabelled(map);
    let moved = |l: &str| map.get(l).cloned().unwrap_or_else(|| l.to_string());
    // Jumper bars: labels rewritten, re-collapsed in the new plan order.
    let old_order = positions(doc, c);
    let mut new_order: Vec<String> = old_order.iter().filter(|l| !taken.contains(*l)).map(|l| moved(l)).chain(moves.added.clone()).collect();
    new_order.sort_by_key(|l| jumper_bars::natural_key(l));
    new_order.dedup();
    let mut removed: Vec<u32> = Vec::new();
    for (n, j) in &mut strip.jumper_bars {
        let p = &j.positions;
        let before = p.text();
        // A jumper bar that is not on one level and one point (a cross-level jumper bar, items on different levels
        // or points) is rewritten span by span, each on its own level and point, both ends of each range kept.
        let (Some(level), Some(point), false) = (p.level(), p.point(), p.crosses_levels()) else {
            let mut parts: Vec<String> = Vec::new();
            // The levels and positions it still names: fewer than two is no jumper bar.
            let mut named = 0;
            for (item, sp) in p.0.iter().zip(p.spans()) {
                match sp {
                    jumper_bars::Span::Levels { position, .. } if taken.contains(&position) => {}
                    jumper_bars::Span::Levels { position, lo, hi } => {
                        named += 2;
                        let q = moved(&position);
                        // A cross-level jumper bar names both levels (`1.1-1.3`).
                        parts.push(format!("{q}.{lo}-{q}.{hi}"));
                    }
                    jumper_bars::Span::Positions { level, point, .. } => {
                        let one = Positions(vec![item.clone()]);
                        let mut sel: Vec<String> = one.select(&old_order).into_iter().filter(|l| !taken.contains(*l)).map(|l| moved(l)).collect();
                        sel.extend(one.missing(&old_order));
                        if sel.is_empty() {
                            continue;
                        }
                        named += sel.len();
                        let mut references: Vec<&String> = sel.iter().collect();
                        references.sort_by_key(|l| (new_order.iter().position(|o| o == *l).unwrap_or(usize::MAX), jumper_bars::natural_key(l)));
                        references.dedup();
                        parts.push(crate::terminal_strips::terminal_blocks::jumper_bar_text(&references, &new_order, level, point));
                    }
                }
            }
            if named < 2 {
                lines.push(format!("{tag}: jumper bar {before} removed (its positions {why})"));
                removed.push(*n);
                continue;
            }
            let after = parts.join(", ");
            if after != before
                && let Ok(np) = jumper_bars::parse(&after)
            {
                lines.push(format!("{tag}: jumper bar {before} \u{2192} {after}"));
                j.positions = np;
            }
            continue;
        };
        let selected: Vec<&String> = p.select(&old_order);
        let dropped: Vec<&String> = selected.iter().copied().filter(|l| taken.contains(*l)).collect();
        let mut labels: Vec<String> = selected.iter().filter(|l| !taken.contains(**l)).map(|l| moved(l)).collect();
        labels.extend(p.missing(&old_order));
        if !dropped.is_empty() {
            let names: Vec<&str> = dropped.iter().map(|l| l.as_str()).collect();
            let why = format!("{} {why}", names.join(", "));
            if labels.len() < 2 {
                lines.push(format!("{tag}: jumper bar {before} removed ({why})"));
                removed.push(*n);
                continue;
            }
            lines.push(format!("{tag}: jumper bar {before} leaves {why}"));
        }
        let mut references: Vec<&String> = labels.iter().collect();
        references.sort_by_key(|l| (new_order.iter().position(|o| o == *l).unwrap_or(usize::MAX), jumper_bars::natural_key(l)));
        references.dedup();
        let after = crate::terminal_strips::terminal_blocks::jumper_bar_text(&references, &new_order, level, point);
        if after != before
            && let Ok(np) = jumper_bars::parse(&after)
        {
            lines.push(format!("{tag}: jumper bar {before} \u{2192} {after}"));
            j.positions = np;
        }
    }
    for n in removed {
        strip.jumper_bars.remove(&n);
    }
    if strip != *was {
        let after = ecad_model::Device { device_type: ecad_model::DeviceType::TerminalStrip(strip), ..d.clone() };
        out.push(Op::ModifyDevice { id: c, before: d.clone(), after });
    }
}
