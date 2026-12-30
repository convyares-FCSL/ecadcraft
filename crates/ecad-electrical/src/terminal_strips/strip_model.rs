//! The strip model: a strip's rows and accessories as derived from the drawing,
//! and [`Strips`], the set kept with the report models and its update map.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::derive::Place;
use ecad_model::objects::devices::GapItem;
use ecad_model::objects::parts::PartLine;
use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, End, PageId, Pt, RepresentationId, RouteEnd, RouteId, StripItemId, WireId};

use super::*;
use crate::checks::{Fill, Sentence};
use crate::pages::generated::MISSING;
use crate::reports::PageCx;
use crate::reports::bom::Qty;
use crate::reports::kept::ReportModels;

/// One conductor on one clamp of a terminal.
#[derive(Debug, Clone, PartialEq)]
pub struct SideCell {
    /// The clamp it is on, from 1.
    pub clamp: u8,
    /// The wire; `None` for a line that ends in a continuation with no counterpart (it carries no wire).
    pub conductor: Option<WireId>,
    /// The far end as shown (`-K01:A1`, `24V >`); `None` for a loose end.
    pub target: Option<String>,
    pub wire: Option<String>,
    /// Whether a number is due: false for a cable core while the project does not number cores
    /// ([`crate::reports::WireRow::takes_number`]).
    pub takes_number: bool,
    pub cable: Option<(CableId, Option<String>)>,
    /// The member's stored core label.
    pub core: Option<String>,
    /// The core's colour code (`BN`): its own stored colour, else a colour-code label, else its cable type's colour at
    /// its place ([`crate::cables::words::core_colour`]).
    pub colour: Option<String>,
    /// Its cross-section, as the wire list has it ([`crate::reports::WireRow::size`]); `None` where nothing gives one.
    pub size: Option<String>,
    /// The far end's component (a device or a continuation).
    pub far: Option<DeviceId>,
}

impl SideCell {
    /// The wire number as every terminal plan shows it: empty where none is due, `None` where one is missing. From the third
    /// clamp on it says the terminal's clamp first, as clamp 2's side holds those too: beside the wire, where the terminal
    /// is, never by the far end, which has clamps of its own.
    pub fn number_said(&self) -> Option<Sentence> {
        let number = self.wire.as_deref().or((!self.takes_number).then_some(""));
        if self.clamp < 3 {
            return number.map(Sentence::subject);
        }
        Some(match number {
            Some("") => on_clamp(self.clamp.to_string()),
            n => Sentence::new("clamp {clamp}: {wire}").with("clamp", usize::from(self.clamp)).with("wire", n.unwrap_or(MISSING)),
        })
    }
}

/// A wire bridge on one row: terminals of the strip joined by wires between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowBridge {
    /// Its group: 1, 2… per strip, in plan order.
    pub group: usize,
    /// The clamps its wires land on.
    pub clamps: BTreeSet<u8>,
}

/// One wire bridge's line on a strip page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeLine {
    pub group: usize,
    /// Its line beside the terminals, from 0: two bridges that pass one row are on two lanes.
    pub lane: usize,
    /// The terminals it goes through, as [`StripData::bar_points`].
    pub points: Vec<(usize, BarSide)>,
}

/// A line drawn from a terminal whose far end is on nothing: it carries no wire until it is joined.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenLine {
    /// The clamp it is drawn from.
    pub clamp: u8,
    pub route: RouteId,
    /// Where its free end is.
    pub page: PageId,
    pub at: Pt,
}

/// One row of a strip's plan: one level of a position (a one-level position is
/// one row).
#[derive(Debug, Clone, PartialEq)]
pub struct BlockRow {
    /// Its item on the strip, the same whatever its number or type becomes; `None` for a terminal the strip does not hold yet.
    pub item: Option<StripItemId>,
    /// The level's terminal (its lowest clamp); `None` for a free or spare row.
    pub connection_point: Option<ConnectionPointId>,
    /// Every connection point of the level's drawing (its clamps), `connection_point` first.
    pub points: Vec<ConnectionPointId>,
    /// The **position** label (what jumper bars, accessories and renumbering name).
    pub label: String,
    /// The shown label: `1.L`, or the level's own label.
    pub shown: String,
    pub label_overridden: bool,
    /// The level number (1 = top deck) and its name.
    pub level: u32,
    pub level_name: String,
    /// The position's type.
    pub ty: &'static crate::terminal_strips::terminal_blocks::BlockType,
    /// A level of a drawn position that no symbol draws.
    pub free: bool,
    pub pe: bool,
    /// A fuse position's rating (`rating.<p>`).
    pub rating: Option<String>,
    /// The potential each side's net carries (clamp 1; clamp 2 and any after it), as one text; several joined in one net are
    /// all named.
    pub potentials: [Option<String>; 2],
    /// The internal bridge group of the position's type this level is in (1…).
    pub internal_bridge: Option<usize>,
    /// The conductors on each clamp: `clamps[0]` is clamp 1. As many entries as the level's highest clamp drawn.
    pub clamps: Vec<Vec<SideCell>>,
    /// The lines drawn from it that end on nothing.
    pub open: Vec<OpenLine>,
    /// The wire bridges it is on, clamp 1's first; at most one unless the terminal breaks the net.
    pub bridges: Vec<RowBridge>,
    pub place: Option<Place>,
    pub go: Option<(PageId, Pt)>,
    /// What it is bought as, when its position has a part of its own; else its type's ([`StripData::types`]).
    pub part: Option<Box<PartLine>>,
    /// Whether a terminal plan goes on to a new sheet at it: on a position's first row, never on the strip's first.
    pub new_sheet: bool,
}

impl BlockRow {
    /// A position the offer adds, with no level drawn.
    pub fn spare(&self) -> bool {
        self.connection_point.is_none() && !self.free
    }

    /// `drawn`, `free` or `spare`.
    pub fn state(&self) -> &'static str {
        if self.free {
            "free"
        } else if self.connection_point.is_none() {
            "spare"
        } else {
            "drawn"
        }
    }

    /// The potentials on it, those of its two sides where they differ.
    pub fn potential(&self) -> String {
        match &self.potentials {
            [Some(a), Some(b)] if a != b => format!("{a}, {b}"),
            [a, b] => a.as_ref().or(b.as_ref()).cloned().unwrap_or_default(),
        }
    }

    /// Whether the position's type breaks the net (disconnect, fuse).
    pub fn breaks(&self) -> bool {
        self.ty.breaks
    }

    /// The conductors on clamp `n` (from 1); empty for a clamp the level does not have.
    pub fn clamp(&self, n: usize) -> &[SideCell] {
        n.checked_sub(1).and_then(|i| self.clamps.get(i)).map_or(&[], Vec::as_slice)
    }

    /// The conductors on one side of the terminal, as plans and the strip page show them: side 1 is clamp 1; side 2 is
    /// clamp 2 and any further clamp, in clamp order.
    pub fn side(&self, n: usize) -> Vec<&SideCell> {
        if n < 2 { self.clamp(1).iter().collect() } else { self.clamps.iter().skip(1).flatten().collect() }
    }

    /// The bridges the row is on: each one's group, and where the terminal breaks the net the clamps its wires land on
    /// (`2`; `1+2` for one on both).
    pub fn bridge_clamps(&self) -> impl Iterator<Item = (usize, Option<String>)> + '_ {
        let clamps = |b: &RowBridge| b.clamps.iter().map(ToString::to_string).collect::<Vec<_>>().join("+");
        self.bridges.iter().map(move |b| (b.group, self.breaks().then(|| clamps(b))))
    }

    /// The lines the row takes in a plan: its most conductors on one side ([`BlockRow::side`]), at least 1.
    pub fn lines(&self) -> usize {
        self.clamp(1).len().max(self.clamps.iter().skip(1).map(Vec::len).sum()).max(1)
    }

    fn blank(label: String, ty: &'static crate::terminal_strips::terminal_blocks::BlockType, level: u32, level_name: String) -> BlockRow {
        BlockRow {
            item: None,
            connection_point: None,
            points: Vec::new(),
            shown: label.clone(),
            label,
            label_overridden: false,
            level,
            level_name,
            ty,
            free: false,
            pe: ty.pe_level == Some(level),
            rating: None,
            potentials: [None, None],
            internal_bridge: None,
            clamps: Vec::new(),
            open: Vec::new(),
            bridges: Vec::new(),
            place: None,
            go: None,
            part: None,
            new_sheet: false,
        }
    }
}

/// One terminal type on a strip: positions drawn and spare, and its BOM part data.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeCount {
    pub ty: &'static crate::terminal_strips::terminal_blocks::BlockType,
    pub drawn: usize,
    pub spare: usize,
    /// How many of its part each position takes.
    pub each: Qty,
    /// How many of them are bought as a part of their own ([`StripData::own_parts`]).
    pub own: usize,
    /// The part as resolved: the fields below in one line.
    pub line: PartLine,
    pub manufacturer_part_no: Option<String>,
    pub manufacturer: Option<String>,
    /// Read at the level its part number came from.
    pub supplier_part_no: Option<String>,
    pub supplier: Option<String>,
    pub description: String,
    /// The words of `description`, when ECAD worked them out: they print in the drawing language.
    pub worked: Option<Sentence>,
    /// Whether `description` is the part's own words, not the strip's or a default.
    pub described: bool,
    /// The sizes it is sold in.
    pub pack_size: ecad_model::objects::bom::PackSizes,
    /// Where the BOM lists it, when that was chosen.
    pub on_bom: Option<ecad_model::objects::parts::OnBom>,
}

impl TypeCount {
    /// Positions, drawn and spare.
    pub fn qty(&self) -> usize {
        self.drawn + self.spare
    }

    /// BOM quantity: its positions but those bought as a part of their own.
    pub fn bought(&self) -> usize {
        self.qty().saturating_sub(self.own)
    }

    /// Whether it is on the BOM: some positions, and a part that names something to buy (a manufacturer, part number,
    /// supplier or supplier part number).
    pub fn on_bom(&self) -> bool {
        self.bought() > 0
            && (self.manufacturer.is_some() || self.manufacturer_part_no.is_some() || self.supplier.is_some() || self.supplier_part_no.is_some())
    }
}

/// Terminals of one type that have the same part of their own.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnPart {
    /// Their position labels, in plan order.
    pub positions: Vec<String>,
    pub bought: TypeCount,
}

/// One strip's derived data.
#[derive(Debug, Clone, PartialEq)]
pub struct StripData {
    pub component: DeviceId,
    pub tag: String,
    /// Whether it has a tag, its own or as a sub-part; its parts are on the BOM either way.
    pub tagged: bool,
    pub location: Option<String>,
    pub offer: Option<Offer>,
    /// The `connection_points` text when it could not be read (shown, not used).
    pub drawn: usize,
    pub drawn_pe: usize,
    pub spare: usize,
    pub spare_pe: usize,
    pub rows: Vec<BlockRow>,
    pub manufacturer_part_no: Option<String>,
    pub manufacturer: Option<String>,
    pub description: Option<String>,
    /// Terminals drawn with a label an earlier one has: (label, the second terminal); a level
    /// drawn twice (`level-twice`).
    pub twice: Vec<(String, ConnectionPointId)>,
    /// Levels drawn with fewer than two clamps (label shown, its terminal): a Checks error each.
    pub one_clamp: Vec<(String, ConnectionPointId)>,
    /// Positions and their BOM part data per type, in catalogue order (types with
    /// positions only).
    pub types: Vec<TypeCount>,
    /// The terminals bought as a part of their own, by part, in plan order.
    pub own_parts: Vec<OwnPart>,
    /// Positions whose levels are drawn by symbols of another type: (position, a terminal).
    pub mixed: Vec<(String, ConnectionPointId)>,
    /// Jumper bars naming levels their positions lack: (jumper bar number, the items as written).
    pub level_missing: Vec<(u32, Vec<String>)>,
    /// Fuse positions with no rating.
    pub no_rating: usize,
    /// Entries of its offer and terminal parts naming a terminal type no library has.
    pub unknown_types: usize,
    /// Each row's position index.
    pos_of_row: Vec<usize>,
    /// The type word of each `mixed` terminal's own symbol.
    mixed_types: BTreeMap<ConnectionPointId, &'static str>,
    /// Lines of its terminal plan section (its heading first): kept with the strip, so sheet counts never walk the
    /// rows ([`StripData::sheets`]).
    pub lines: usize,
    /// The lines of that section, counted after its heading, at which it goes on to a new sheet.
    pub breaks: Vec<usize>,
    /// The accessories placed and the jumper bars.
    pub acc: crate::terminal_strips::accessories::StripAcc,
}

impl StripData {
    /// Sheets of its terminal plan section at `per` lines a sheet: its heading is repeated on each sheet.
    #[must_use]
    pub fn sheets(&self, per: usize) -> usize {
        let (rows, room) = (self.lines.saturating_sub(1), per.saturating_sub(1).max(1));
        let ends = self.breaks.iter().copied().chain([rows]);
        let starts = std::iter::once(0).chain(self.breaks.iter().copied());
        starts.zip(ends).map(|(a, b)| b.saturating_sub(a).div_ceil(room).max(1)).sum()
    }

    /// `12 positions: 10 drawn, 2 spare`, or `4 drawn` with no offer.
    pub fn counts(&self) -> Sentence {
        match self.offer {
            Some(o) => Sentence::new("{positions} positions: {drawn} drawn, {spare} spare")
                .with("positions", o.positions)
                .with("drawn", self.drawn)
                .with("spare", self.spare),
            None => Sentence::new("{n} drawn").with("n", self.drawn),
        }
    }

    /// What accessory `acc` in a gap is called in the plan; the strip label with the strip's tag.
    pub(crate) fn gap_words(&self, acc: &crate::terminal_strips::accessories::Acc) -> Sentence {
        match acc {
            crate::terminal_strips::accessories::Acc::Gap(GapItem::StripLabel) => {
                Sentence::new("strip label {strip}").with("strip", self.tag.as_str())
            }
            _ => acc.words(),
        }
    }

    /// Feed-through and PE quantities for the BOM: drawn plus spare of each type.
    pub fn quantities(&self) -> (usize, usize) {
        let q = |key: crate::symbols::StarterKey| self.types.iter().find(|t| t.ty.key == key).map_or(0, TypeCount::qty);
        (q(crate::symbols::StarterKey::TerminalBlock), q(crate::symbols::StarterKey::TerminalBlockPe))
    }

    /// The types whose drawn positions are more than the offer gives them.
    pub fn over_offer(&self) -> Vec<(&TypeCount, u32)> {
        let Some(o) = self.offer else { return Vec::new() };
        if o.counts_together(self.types.iter().map(|t| t.ty)) {
            return match self.types.first() {
                Some(t) if self.drawn > o.positions as usize => vec![(t, o.positions)],
                _ => Vec::new(),
            };
        }
        self.types.iter().filter(|t| t.drawn > o.of(t.ty) as usize).map(|t| (t, o.of(t.ty))).collect()
    }

    /// What its terminals are bought as: each type's part, then each part some terminals have of their own.
    pub fn bought(&self) -> impl Iterator<Item = &TypeCount> {
        self.types.iter().chain(self.own_parts.iter().map(|p| &p.bought))
    }

    /// Which of its own fields it leaves blank (the Checks list's `required-blank` counts), in
    /// [`BLANK_FIELDS`] order: its offer; a terminal manufacturer, part number, supplier or supplier part number of any
    /// type it has (on a strip with a tag only); a level of a multi-level position
    /// with no label of its own.
    pub fn blanks(&self) -> [bool; 6] {
        let part = |f: fn(&TypeCount) -> bool| self.tagged && self.bought().any(|t| t.bought() > 0 && f(t));
        [
            self.offer.is_none(),
            part(|t| t.manufacturer.is_none()),
            part(|t| t.manufacturer_part_no.is_none()),
            part(|t| t.supplier.is_none()),
            part(|t| t.supplier_part_no.is_none()),
            self.rows.iter().any(|r| r.ty.multi() && !r.label_overridden),
        ]
    }

    /// The highest drawn terminal (by label), for the too-many-terminals go-to.
    pub fn highest(&self) -> Option<&BlockRow> {
        self.rows.iter().rev().find(|r| r.connection_point.is_some())
    }

    /// The highest drawn row of type `t`.
    pub fn highest_of(&self, t: &crate::terminal_strips::terminal_blocks::BlockType) -> Option<&BlockRow> {
        self.rows.iter().rev().find(|r| r.connection_point.is_some() && r.ty == t)
    }

    /// The plan index of row `i`'s position (rows of one position share it).
    pub fn position_index(&self, i: usize) -> usize {
        self.pos_of_row.get(i).copied().unwrap_or(0)
    }

    /// The type word of the symbol that draws terminal `t` (`position-mixed`).
    pub fn other_type_word(&self, t: ConnectionPointId) -> &'static str {
        self.mixed_types.get(&t).copied().unwrap_or("?")
    }

    /// Whether row `i` is the first row of its position.
    pub fn first_of_position(&self, i: usize) -> bool {
        i == 0 || self.rows.get(i - 1).zip(self.rows.get(i)).is_some_and(|(a, b)| a.label != b.label)
    }

    /// A drawn row by terminal.
    pub fn row_of(&self, t: ConnectionPointId) -> Option<&BlockRow> {
        self.rows.iter().find(|r| r.connection_point == Some(t))
    }

    /// The plan in physical order: `acc.start`'s items, each position followed
    /// by its `acc.after` items, then `acc.end`'s items. With `accessories` off, the plain rows only.
    pub fn plan(&self, accessories: bool) -> Vec<PlanItem<'_>> {
        let mut out = Vec::with_capacity(self.rows.len() + self.acc.gap_rows());
        fn gap<'a>(out: &mut Vec<PlanItem<'a>>, on: bool, g: &'a str, items: &'a [crate::terminal_strips::accessories::Acc]) {
            if on {
                out.extend(items.iter().map(|a| PlanItem::Gap { gap: g, acc: a }));
            }
        }
        gap(&mut out, accessories, "start", &self.acc.start);
        for (i, r) in self.rows.iter().enumerate() {
            out.push(PlanItem::Block(i, r));
            let last_of_label = self.rows.get(i + 1).is_none_or(|n| n.label != r.label);
            if last_of_label && let Some(items) = self.acc.after.get(&r.label) {
                gap(&mut out, accessories, &r.label, items);
            }
        }
        gap(&mut out, accessories, "end", &self.acc.end);
        out
    }

    /// The jumper bars whose lines pass plan row `i`: (jumper bar, whether it joins that row's terminal). One that
    /// passes without joining skips the terminal, or is on another level of its position.
    pub fn jumper_bars_at(&self, i: usize) -> Vec<(&crate::terminal_strips::accessories::JumperBarInfo, bool)> {
        let passes = |l: &crate::terminal_strips::accessories::JumperBarInfo| l.rows().is_some_and(|(a, z)| a <= i && i <= z);
        self.acc.jumper_bars.iter().filter(|l| passes(l)).map(|l| (l, l.joins(i))).collect()
    }

    /// What jumper bar `l`'s line goes through, in plan order: each terminal it joins (its plan row) and the side it is
    /// on there. A terminal that breaks the net is joined on the side of the clamp named, on both when both are; at any
    /// other terminal, whose clamps are one piece of metal, the line keeps the side it is on.
    pub fn bar_points(&self, l: &crate::terminal_strips::accessories::JumperBarInfo) -> Vec<(usize, BarSide)> {
        let Some((first, last)) = l.rows() else { return Vec::new() };
        let rows: Vec<(usize, Vec<u8>)> = (first..=last).filter(|i| l.joins(*i)).map(|i| (i, l.clamps_at(i).collect())).collect();
        self.sides(&rows, BarSide::Clamp1)
    }

    /// The wire bridges, by group: each one's line goes through its terminals as a jumper bar's does.
    pub fn bridge_lines(&self) -> Vec<BridgeLine> {
        let mut groups: BTreeMap<usize, Vec<(usize, Vec<u8>)>> = BTreeMap::new();
        for (i, r) in self.rows.iter().enumerate() {
            for b in &r.bridges {
                groups.entry(b.group).or_default().push((i, b.clamps.iter().copied().collect()));
            }
        }
        // Groups are in the order of their first rows: each takes the first lane whose last bridge ends before it.
        let mut ends: Vec<usize> = Vec::new();
        let mut out = Vec::with_capacity(groups.len());
        for (group, rows) in groups {
            let (Some(first), Some(last)) = (rows.first().map(|r| r.0), rows.last().map(|r| r.0)) else { continue };
            let lane = ends.iter().position(|end| *end < first).unwrap_or(ends.len());
            match ends.get_mut(lane) {
                Some(end) => *end = last,
                None => ends.push(last),
            }
            out.push(BridgeLine { group, lane, points: self.sides(&rows, BarSide::Clamp2) });
        }
        out
    }

    /// The side a line is on at each of `rows` (plan rows with the clamps it joins there, in plan order); `else_on` where
    /// no terminal on it breaks the net.
    fn sides(&self, rows: &[(usize, Vec<u8>)], else_on: BarSide) -> Vec<(usize, BarSide)> {
        let named = |(i, clamps): &(usize, Vec<u8>)| -> Vec<BarSide> {
            let mut sides: Vec<BarSide> = if self.rows.get(*i).is_some_and(BlockRow::breaks) {
                clamps.iter().map(|c| if *c < 2 { BarSide::Clamp1 } else { BarSide::Clamp2 }).collect()
            } else {
                Vec::new()
            };
            sides.dedup();
            sides
        };
        let mut side = rows.iter().find_map(|r| named(r).first().copied()).unwrap_or(else_on);
        let mut out = Vec::new();
        for r in rows {
            let i = r.0;
            let mut at = named(r);
            if at.is_empty() {
                at.push(side);
            } else if at.first() != Some(&side) {
                at.reverse();
            }
            for s in at {
                side = s;
                out.push((i, s));
            }
        }
        out
    }

    /// The clamps the jumper bars on plan row `i` are on, where its terminal breaks the net, bar by bar in lane order:
    /// `1`, `2` (once when all are on the same), `1, 2`; `1+2` for one bar on both. `None` on any other terminal, and on one no bar joins.
    pub fn bar_clamps(&self, i: usize) -> Option<String> {
        self.rows.get(i).filter(|r| r.breaks())?;
        let mut on: Vec<_> = self.acc.jumper_bars.iter().filter(|l| l.joins(i)).collect();
        on.sort_by_key(|l| l.lane);
        let clamps = |l: &crate::terminal_strips::accessories::JumperBarInfo| l.clamps_at(i).map(|c| c.to_string()).collect::<Vec<_>>().join("+");
        let mut each: Vec<String> = on.into_iter().map(clamps).collect();
        // All on the same: said once.
        if each.iter().all(|c| Some(c) == each.first()) {
            each.truncate(1);
        }
        (!each.is_empty()).then(|| each.join(", "))
    }

    /// The jumper bars and bridges cell of a terminal row: `bridge n` per wire bridge (`bridge n clamp 2` where the
    /// terminal breaks the net), then one mark per jumper bar lane: `●` on a terminal it joins, `┆` past one it does not;
    /// then the clamps joined where it breaks the net.
    pub(crate) fn joins_cell(&self, i: usize) -> Sentence {
        let bridges: Vec<Sentence> = self.rows.get(i).into_iter().flat_map(BlockRow::bridge_clamps).map(bridge).collect();
        let mut bars = String::new();
        let at = self.jumper_bars_at(i);
        let lanes = at.iter().map(|(l, _)| l.lane + 1).max().unwrap_or(0);
        if lanes > 0 {
            let mut marks = vec![' '; lanes];
            for (l, on) in &at {
                if let Some(m) = marks.get_mut(l.lane) {
                    *m = if *on { '\u{25cf}' } else { '\u{2506}' };
                }
            }
            if !bridges.is_empty() {
                bars.push(' ');
            }
            bars.extend(marks);
        }
        let joins = Sentence::new(JOINS).with("bridges", Fill::Saids(bridges)).with("bars", bars);
        match self.bar_clamps(i) {
            Some(clamps) => joins.with("clamps", Sentence::new(AFTER_BARS).with("clamps", on_clamp(clamps))),
            None => joins.with("clamps", ""),
        }
    }
}

/// The bridges of a terminal row, then its jumper bars and the clamps they are on.
const JOINS: &str = "{bridges}{bars}{clamps}";
/// The clamps, after the bars' marks.
const AFTER_BARS: &str = " {clamps}";

/// One bridge of a row by its number: `bridge 2`, or where the terminal breaks the net `bridge 2 clamp 1+2`.
pub(crate) fn bridge((group, clamps): (usize, Option<String>)) -> Sentence {
    match clamps {
        Some(c) => Sentence::new("bridge {n} clamp {clamps}").with("n", group).with("clamps", c),
        None => Sentence::new("bridge {n}").with("n", group),
    }
}

/// Where the terminal breaks the net, the clamps something is on: `clamp 1+2`.
pub(crate) fn on_clamp(clamps: String) -> Sentence {
    Sentence::new("clamp {clamps}").with("clamps", clamps)
}

/// The side of a terminal's break a jumper bar is on: clamp 1's, or that of clamp 2 and any after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarSide {
    Clamp1,
    Clamp2,
}

/// One row of a strip's plan in physical order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanItem<'a> {
    /// An accessory in a gap: `start`, `end` or the label it follows.
    Gap { gap: &'a str, acc: &'a crate::terminal_strips::accessories::Acc },
    /// A position (its index in [`StripData::rows`]).
    Block(usize, &'a BlockRow),
}

/// The strip fields [`StripData::blanks`] reads, in its order.
pub const BLANK_FIELDS: [ecad_model::objects::fields::FieldId; 6] = {
    use ecad_model::objects::fields::FieldId as F;
    [F::StripOffer, F::StripMaker, F::StripNumber, F::StripSupplier, F::StripOrderCode, F::StripLevelLabel]
};

/// The strips of a project, worked out with the report models.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Strips {
    pub strips: BTreeMap<DeviceId, StripData>,
}

impl Strips {
    /// Every strip, from scratch.
    pub fn build(doc: &Document, o: &ReportModels, cx: &PageCx) -> Strips {
        let mut s = Strips::default();
        for c in doc.devices().keys().filter(|c| strip_of(doc, **c).is_some()) {
            let d = strip_data(doc, *c, o, cx);
            s.strips.insert(*c, d);
        }
        s
    }

    /// The strips sorted by tag naturally.
    pub fn sorted(&self) -> Vec<&StripData> {
        let mut v: Vec<&StripData> = self.strips.values().collect();
        v.sort_by(|a, b| crate::locations::natural_key(&a.tag).cmp(&crate::locations::natural_key(&b.tag)).then(a.component.cmp(&b.component)));
        v
    }

    /// Sheets of every strip's terminal plan section at `per` lines a sheet (O(strips), never the rows).
    #[must_use]
    pub fn sheets(&self, per: usize) -> usize {
        self.strips.values().map(|s| s.sheets(per)).sum::<usize>().max(1)
    }

    pub fn get(&self, c: DeviceId) -> Option<&StripData> {
        self.strips.get(&c)
    }

    /// How many strips.
    pub fn len(&self) -> usize {
        self.strips.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strips.is_empty()
    }
}

/// The cell of a terminal's conductor's far end, worked out like the wire report's.
fn far_cell(doc: &Document, o: &ReportModels, w: WireId, far: End, cx: &PageCx) -> (Option<String>, Option<DeviceId>) {
    let Some(cond) = doc.wires().get(&w) else { return (None, None) };
    let t = cond.end(far);
    let comp = doc.connection_points().get(&t).and_then(|x| x.device());
    let cell = o.end_cell_of(doc, Some(t), None, cx);
    (cell.text(doc.settings().reference_style()), comp)
}

/// The potential of the net connection point `t` is on; where a jumper bar or wire joins several, all of them.
pub(crate) fn potential_at(doc: &Document, t: ConnectionPointId) -> Option<String> {
    let conn = doc.connectivity();
    let net = conn.net(conn.net_of_connection_point(t)?)?;
    let w = &doc.settings().wiring;
    let mut names: BTreeSet<String> = net.potentials.keys().map(|id| w.potential_name(*id)).collect();
    names.extend(ecad_model::connectivity::wiring::net_potential(doc, net).name);
    (!names.is_empty()).then(|| names.into_iter().collect::<Vec<_>>().join(" + "))
}

/// The names of the continuations with no counterpart that the lines from connection point `t` end at. Such a line carries no wire.
pub(crate) fn open_continuations(doc: &Document, t: ConnectionPointId) -> Vec<String> {
    let mut out = Vec::new();
    for r in doc.routes_at(t) {
        if ecad_model::connectivity::wire_order::wire_of_route(doc, r).is_some() {
            continue;
        }
        let Some(route) = doc.routes().get(&r) else { continue };
        let Some(far) = route.ends.iter().filter_map(|e| e.point()).find(|p| *p != t) else { continue };
        let Some(a) = doc.connection_points().get(&far).and_then(|p| p.owner.aid()) else { continue };
        out.extend(Some(crate::continuations::display_name(doc, a)).filter(|name| !name.is_empty()));
    }
    out
}

/// Whether a line from one of `points` ends on nothing.
pub(crate) fn ends_open(doc: &Document, points: &[ConnectionPointId]) -> bool {
    !open_lines(doc, points).is_empty()
}

/// The lines from a level's connection points `points` that end on nothing, by the rule of the Checks list's open ends: a
/// supply's feed is none.
fn open_lines(doc: &Document, points: &[ConnectionPointId]) -> Vec<OpenLine> {
    let on_a_side = |t: &ConnectionPointId| doc.connection_points().get(t).and_then(|x| x.key.as_ref()).is_some_and(|k| k.edge().is_some());
    let mut out = Vec::new();
    for t in points {
        for r in doc.routes_at(*t) {
            let Some(route) = doc.routes().get(&r) else { continue };
            let free = match route.ends {
                [RouteEnd::Free, RouteEnd::Point(_)] => route.points.first(),
                [RouteEnd::Point(_), RouteEnd::Free] => route.points.last(),
                _ => None,
            };
            let Some(at) = free.copied() else { continue };
            // The sides of a terminal's circle are one point.
            let feed = if on_a_side(t) {
                points.iter().filter(|x| on_a_side(x)).any(|x| crate::checks::nets::feeds(doc, *x))
            } else {
                crate::checks::nets::feeds(doc, *t)
            };
            if !feed {
                let clamp = crate::terminal_strips::terminal_blocks::level_of(doc, *t).1.max(1);
                out.push(OpenLine { clamp, route: r, page: route.page, at });
            }
        }
    }
    out
}

fn clean(v: Option<impl AsRef<str>>) -> Option<String> {
    v.map(|s| s.as_ref().trim().to_string()).filter(|s| !s.is_empty())
}

/// The terminal blocks on a strip's rail, in rail order, each with its type: what a spare keeps its number or name and its
/// type by ([`spare_positions`]).
pub(crate) fn listed(
    strip: &ecad_model::objects::devices::TerminalStrip,
) -> Vec<(&str, &'static crate::terminal_strips::terminal_blocks::BlockType)> {
    strip.blocks().filter_map(|(_, b)| Some((b.label.as_str(), crate::terminal_strips::terminal_blocks::by_type_ref(b.terminal_type)?))).collect()
}

/// The spare positions offer `off` gives a strip whose drawn positions are `drawn` (label and type), per type in the
/// offer's order. One on the rail already (`listed`) keeps its number or name while the offer has one of its type left, the
/// first on the rail first. The rest are given the lowest free numbers, type by type (feed-through first). An offer with no
/// type codes gives its new PE spares after the last drawn PE terminal, or last while none is drawn.
pub(crate) fn spare_positions(
    off: &Offer, drawn: &[(&str, &'static crate::terminal_strips::terminal_blocks::BlockType)],
    listed: &[(&str, &'static crate::terminal_strips::terminal_blocks::BlockType)],
) -> Vec<(String, &'static crate::terminal_strips::terminal_blocks::BlockType)> {
    use crate::terminal_strips::terminal_blocks as tt;
    let mut taken: BTreeSet<&str> = drawn.iter().map(|(l, _)| *l).collect();
    let of_type = |ty: &tt::BlockType| drawn.iter().filter(|(_, t)| std::ptr::eq(*t, ty)).count();
    let (ft, pe) = (tt::feedthrough(), tt::by_key(crate::symbols::StarterKey::TerminalBlockPe).unwrap_or_else(tt::feedthrough));
    let together = off.counts_together(drawn.iter().map(|(_, t)| *t));
    let mut want: Vec<(&'static tt::BlockType, usize)> = if together {
        let spare = (off.positions as usize).saturating_sub(drawn.len());
        let of_pe = (off.pe as usize).saturating_sub(of_type(pe)).min(spare);
        vec![(ft, spare - of_pe), (pe, of_pe)]
    } else {
        tt::TYPES.iter().map(|ty| (ty, (off.of(ty) as usize).saturating_sub(of_type(ty)))).collect()
    };
    let mut out = Vec::with_capacity(want.iter().map(|(_, n)| n).sum());
    for (label, ty) in listed {
        if let Some((_, left)) = want.iter_mut().find(|(t, left)| *left > 0 && std::ptr::eq(*t, *ty))
            && taken.insert(label)
        {
            *left -= 1;
            out.push(((*label).to_string(), *ty));
        }
    }
    let new: Vec<u32> = (1..).filter(|n: &u32| !taken.contains(n.to_string().as_str())).take(want.iter().map(|(_, n)| n).sum()).collect();
    if together {
        let of_pe = want.get(1).map_or(0, |(_, n)| *n);
        let last_pe = drawn.iter().filter(|(_, t)| std::ptr::eq(*t, pe)).filter_map(|(l, _)| l.parse::<u32>().ok()).max().unwrap_or(0);
        let pe_set: BTreeSet<u32> = {
            let after = new.iter().filter(|n| last_pe > 0 && **n > last_pe);
            let mut set = BTreeSet::new();
            for n in after.chain(new.iter().rev()) {
                if set.len() >= of_pe {
                    break;
                }
                set.insert(*n);
            }
            set
        };
        out.extend(new.into_iter().map(|n| (n.to_string(), if pe_set.contains(&n) { pe } else { ft })));
    } else {
        let given = want.into_iter().flat_map(|(ty, left)| std::iter::repeat_n(ty, left));
        out.extend(new.into_iter().map(|n| n.to_string()).zip(given));
    }
    out.sort_by_key(|(_, ty)| tt::index_of(ty));
    out
}

/// One strip's data on `doc`.
pub(crate) fn strip_data(doc: &Document, c: DeviceId, o: &ReportModels, cx: &PageCx) -> StripData {
    use crate::terminal_strips::terminal_blocks as tt;
    // Each cable type's core colours, read once per cable.
    let mut type_colours: BTreeMap<CableId, Vec<String>> = BTreeMap::new();
    let strip = doc.devices().get(&c).cloned().unwrap_or_default();
    let typed = strip.device_type.as_strip().cloned().unwrap_or_default();
    let device = o.device(c);
    let location = match device {
        Some(d) => d.location.value.clone(),
        None => crate::locations::resolve(doc, c).value,
    };
    let mut d = StripData {
        component: c,
        tag: crate::devices::tags::tag_shown_of(doc, c).unwrap_or_else(|| "?".into()),
        tagged: crate::locations::is_device(doc, c),
        location: location.clone(),
        offer: strip.device_type.as_strip().and_then(|s| Offer::of_entries(&s.offer)),
        manufacturer_part_no: clean(strip.manufacturer_part_no()),
        manufacturer: clean(strip.manufacturer()),
        description: clean(strip.description.as_ref()),
        drawn: 0,
        drawn_pe: 0,
        spare: 0,
        spare_pe: 0,
        rows: Vec::new(),
        twice: Vec::new(),
        one_clamp: Vec::new(),
        types: Vec::new(),
        own_parts: Vec::new(),
        mixed: Vec::new(),
        level_missing: Vec::new(),
        no_rating: 0,
        unknown_types: typed
            .offer
            .iter()
            .map(|e| e.terminal_type)
            .chain(typed.terminal_parts.iter().map(|p| p.terminal_type))
            .filter(|t| crate::terminal_strips::terminal_blocks::by_type_ref(*t).is_none())
            .count(),
        pos_of_row: Vec::new(),
        mixed_types: BTreeMap::new(),
        lines: 1,
        breaks: Vec::new(),
        acc: crate::terminal_strips::accessories::StripAcc::default(),
    };
    let drawn = drawn_at(doc, c);
    let shown_at: BTreeMap<ConnectionPointId, (RepresentationId, bool, Option<Pt>)> =
        drawn.iter().map(|(t, rid, pe, at)| (*t, (*rid, *pe, *at))).collect();
    let mine: BTreeSet<ConnectionPointId> = doc.connection_points_of(c).map(|(t, _)| t).collect();
    let mut grids: BTreeMap<PageId, ecad_model::document::sheet::Grid> = BTreeMap::new();
    let mut rows: Vec<BlockRow> = Vec::new();
    // Bridges, for groups: union of terminals joined by a bridge.
    let mut parent: BTreeMap<ConnectionPointId, ConnectionPointId> = mine.iter().map(|t| (*t, *t)).collect();
    fn find(p: &mut BTreeMap<ConnectionPointId, ConnectionPointId>, t: ConnectionPointId) -> ConnectionPointId {
        let mut x = t;
        // Bounded by the strip's terminals.
        for _ in 0..=p.len() {
            match p.get(&x) {
                Some(n) if *n != x => x = *n,
                _ => break,
            }
        }
        x
    }
    let mut bridged: BTreeSet<ConnectionPointId> = BTreeSet::new();
    let separator = tt::separator(doc, c);
    let mut names_of: BTreeMap<crate::symbols::StarterKey, Vec<String>> = BTreeMap::new();
    // The conductors on one terminal, under the clamp it is.
    let mut cells = |t: ConnectionPointId, row: &mut BlockRow| {
        let on = tt::level_of(doc, t).1.max(1);
        let clamp = usize::from(on);
        if row.clamps.len() < clamp {
            row.clamps.resize_with(clamp, Vec::new);
        }
        // In the net's wire order, so the same drawing reads the same however its wires are kept.
        let mut landed: Vec<_> = doc.ends_at(t).into_iter().filter_map(|(w, end)| Some((w, end, doc.wires().get(&w)?))).collect();
        landed.sort_by_key(|(w, _, cond)| (cond.net_order, *w));
        for (w, end, cond) in landed {
            let far_end = match end {
                End::A => End::B,
                End::B => End::A,
            };
            let o2 = cond.end(far_end);
            if o2 != t && mine.contains(&o2) {
                // A bridge.
                bridged.insert(t);
                bridged.insert(o2);
                let (ra, rb) = (find(&mut parent, t), find(&mut parent, o2));
                if ra != rb {
                    parent.insert(ra.max(rb), ra.min(rb));
                }
                continue;
            }
            let (target, far) = far_cell(doc, o, w, far_end, cx);
            let cable = doc.cables_of(w).into_iter().next().map(|k| {
                let tag = doc.cables().get(&k).and_then(|x| clean(x.tag_shown().as_deref()));
                (k, tag)
            });
            let member = cable.as_ref().and_then(|(k, _)| {
                let cores = &doc.cables().get(k)?.cores;
                cores.iter().enumerate().find(|(_, m)| m.wire() == Some(w)).map(|(i, m)| (*k, i, m))
            });
            let core = member.and_then(|(_, _, m)| m.label_str().map(str::to_string));
            let colour = member.and_then(|(k, i, m)| match &m.colours {
                Some(c) => Some(c.to_string()),
                None => {
                    let colours = type_colours.entry(k).or_insert_with(|| crate::styles::cable::core_colours(doc, k));
                    crate::cables::words::core_colour(m.label_str().unwrap_or(""), i, colours)
                }
            });
            let row_of = o.wire(w);
            let cell = SideCell {
                clamp: on,
                conductor: Some(w),
                target,
                wire: row_of.and_then(|r| r.wire_number.clone()),
                takes_number: row_of.is_none_or(|r| r.takes_number),
                cable,
                core,
                colour,
                size: row_of.and_then(|r| r.size().cloned()),
                far,
            };
            if let Some(v) = row.clamps.get_mut(clamp - 1) {
                v.push(cell);
            }
        }
        // A line that lands on this clamp and ends in a continuation with no counterpart carries no wire: the
        // clamp still names where it goes, by the continuation's name. A counterpart's reference (a wire) wins.
        for name in open_continuations(doc, t) {
            let cell = SideCell {
                clamp: on,
                conductor: None,
                target: Some(format!("{name} >")),
                wire: None,
                takes_number: true,
                cable: None,
                core: None,
                colour: None,
                size: None,
                far: None,
            };
            if let Some(v) = row.clamps.get_mut(clamp - 1) {
                v.push(cell);
            }
        }
    };
    let positions = tt::positions(doc, c);
    let mut drawn_by_type: [usize; tt::TYPE_COUNT] = [0; tt::TYPE_COUNT];
    for pos in &positions {
        let ty = pos.ty;
        if let Some(n) = drawn_by_type.get_mut(tt::index_of(ty)) {
            *n += 1;
        }
        if let Some(t) = pos.mixed.first() {
            d.mixed.push((pos.label.clone(), *t));
            d.mixed_types.insert(*t, tt::type_of_connection_point(doc, *t).word);
        }
        let fuse_rating = match &strip.device_type {
            ecad_model::DeviceType::TerminalStrip(s) => s.fuse_rating(&pos.label),
            _ => None,
        };
        if ty.key == crate::symbols::StarterKey::TerminalBlockFuse && fuse_rating.is_none() {
            d.no_rating += 1;
        }
        let names = names_of.entry(ty.key).or_insert_with(|| tt::level_names(doc, c, ty)).clone();
        let rating = ty.breaks.then_some(fuse_rating).flatten();
        let mut seen_levels: BTreeSet<u32> = BTreeSet::new();
        // One row per level, free levels included; a level drawn twice adds a row (and a Checks row).
        let max_level = ty.count().max(pos.levels.keys().copied().max().unwrap_or(1));
        for n in 1..=max_level {
            let level_name = names.get(usize::try_from(n.saturating_sub(1)).unwrap_or(0)).cloned().unwrap_or_else(|| n.to_string());
            let derived = if ty.multi() { format!("{}{separator}{level_name}", pos.label) } else { pos.label.clone() };
            let over = typed.level_label(&pos.label, n).map(ToString::to_string);
            let terms: Vec<ConnectionPointId> = pos.levels.get(&n).cloned().unwrap_or_default();
            if terms.is_empty() {
                if n > ty.count() {
                    continue;
                }
                let mut r = BlockRow::blank(pos.label.clone(), ty, n, level_name);
                r.label_overridden = over.is_some();
                r.shown = over.unwrap_or(derived);
                r.free = true;
                r.rating = rating.clone();
                // A level the block joins inside is joined whether or not it is drawn.
                r.internal_bridge = ty.bridges.iter().position(|g| g.iter().any(|m| u32::from(*m) == n)).map(|i| i + 1);
                rows.push(r);
                continue;
            }
            // One row per drawing of the level: the points one symbol shows are its clamps.
            for (k, points) in tt::drawings(doc, &terms).into_iter().enumerate() {
                let mut points = points;
                // Clamp 1 first; points on one clamp top to bottom, then left to right where drawn (an id is new each
                // build, so it only settles points drawn at one place).
                points.sort_by(|a, b| {
                    let at = |x: &ConnectionPointId| shown_at.get(x).and_then(|s| s.2);
                    let (pa, pb) = (at(a), at(b));
                    tt::level_of(doc, *a)
                        .1
                        .cmp(&tt::level_of(doc, *b).1)
                        .then_with(|| match (pa, pb) {
                            (Some(p), Some(q)) => q.y.total_cmp(&p.y).then(p.x.total_cmp(&q.x)),
                            (Some(_), None) => std::cmp::Ordering::Less,
                            (None, Some(_)) => std::cmp::Ordering::Greater,
                            (None, None) => std::cmp::Ordering::Equal,
                        })
                        .then(a.cmp(b))
                });
                let Some(t) = points.first().copied() else { continue };
                let (rid, pe, at) = match points.iter().find_map(|x| shown_at.get(x)) {
                    Some((rid, pe, at)) => (Some(*rid), *pe, *at),
                    None => (None, false, None),
                };
                let page = rid.and_then(|r| doc.representations().get(&r)).map(|r| r.page);
                let mut row = BlockRow::blank(pos.label.clone(), ty, n, level_name.clone());
                row.connection_point = Some(t);
                row.pe = pe || ty.pe_level == Some(n);
                row.label_overridden = over.is_some();
                row.shown = over.clone().unwrap_or_else(|| derived.clone());
                row.rating = rating.clone();
                row.internal_bridge = ty.bridges.iter().position(|g| g.iter().any(|m| u32::from(*m) == n)).map(|i| i + 1);
                row.place = page.zip(at).and_then(|(p, a)| {
                    let grid = grids.entry(p).or_insert_with(|| ecad_model::document::sheet::Grid::of(doc, p));
                    ecad_model::connectivity::derive::place_on(grid, cx.number(p)?, a)
                });
                row.go = page.zip(at);
                for x in &points {
                    cells(*x, &mut row);
                }
                // A level needs two clamps: one drawn with fewer is an error, not a guess.
                let drawn_clamps: BTreeSet<u8> = points.iter().map(|x| tt::level_of(doc, *x).1).collect();
                if drawn_clamps.len() < 2 {
                    d.one_clamp.push((row.shown.clone(), t));
                }
                for x in &points {
                    let side = usize::from(tt::level_of(doc, *x).1 > 1);
                    if let Some(p) = row.potentials.get_mut(side).filter(|p| p.is_none()) {
                        *p = potential_at(doc, *x);
                    }
                }
                row.open = open_lines(doc, &points);
                row.points = points;
                if k > 0 || !seen_levels.insert(n) {
                    d.twice.push((row.shown.clone(), t));
                }
                rows.push(row);
            }
        }
    }
    // Bridges on the clamps of a level that does not break the net are one bridge.
    for r in rows.iter().filter(|r| !r.breaks()) {
        let on: Vec<ConnectionPointId> = r.points.iter().copied().filter(|t| bridged.contains(t)).collect();
        for pair in on.windows(2) {
            if let [a, b] = pair {
                let (ra, rb) = (find(&mut parent, *a), find(&mut parent, *b));
                parent.insert(ra.max(rb), ra.min(rb));
            }
        }
    }
    // Bridge groups, numbered in plan order.
    let mut groups: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
    for r in &mut rows {
        for t in r.points.iter().filter(|t| bridged.contains(t)) {
            let n = groups.len() + 1;
            let group = *groups.entry(find(&mut parent, *t)).or_insert(n);
            let clamp = tt::level_of(doc, *t).1.max(1);
            match r.bridges.iter_mut().find(|b| b.group == group) {
                Some(b) => {
                    b.clamps.insert(clamp);
                }
                None => r.bridges.push(RowBridge { group, clamps: BTreeSet::from([clamp]) }),
            }
        }
    }
    d.drawn = positions.len();
    d.drawn_pe = drawn_by_type.get(1).copied().unwrap_or(0);
    // Spare positions, each with its type's levels.
    let mut spare_by_type: [usize; tt::TYPE_COUNT] = [0; tt::TYPE_COUNT];
    if let Some(off) = d.offer {
        let at: Vec<(&str, &'static tt::BlockType)> = positions.iter().map(|p| (p.label.as_str(), p.ty)).collect();
        for (n, ty) in spare_positions(&off, &at, &listed(&typed)) {
            let names = names_of.entry(ty.key).or_insert_with(|| tt::level_names(doc, c, ty));
            for lvl in 1..=ty.count() {
                let name = names.get(usize::try_from(lvl - 1).unwrap_or(0)).cloned().unwrap_or_else(|| lvl.to_string());
                let mut r = BlockRow::blank(n.clone(), ty, lvl, name.clone());
                let over = typed.level_label(&n, lvl).map(ToString::to_string);
                r.label_overridden = over.is_some();
                r.shown = over.unwrap_or_else(|| if ty.multi() { format!("{n}{separator}{name}") } else { n.clone() });
                rows.push(r);
            }
            if let Some(x) = spare_by_type.get_mut(tt::index_of(ty)) {
                *x += 1;
            }
        }
        d.spare = spare_by_type.iter().sum();
        d.spare_pe = spare_by_type.get(1).copied().unwrap_or(0);
        let rail = crate::terminal_strips::items::rail(doc, c);
        rows.sort_by_cached_key(|r| (rail.key(&r.label), r.level, r.connection_point));
    }
    // The terminals with a part of their own, together by type and part.
    let own: BTreeMap<&str, &PartLine> = typed.blocks().filter_map(|(_, b)| Some((b.label.as_str(), b.part.as_deref()?))).collect();
    let mut own_by_type: [usize; tt::TYPE_COUNT] = [0; tt::TYPE_COUNT];
    if !own.is_empty() {
        let mut group_of: BTreeMap<(usize, String), usize> = BTreeMap::new();
        let mut last: Option<String> = None;
        for r in &mut rows {
            let Some(line) = own.get(r.label.as_str()) else { continue };
            let line = line.over(&type_part(doc, &strip, r.ty));
            if last.as_ref() != Some(&r.label) {
                let (i, spare) = (tt::index_of(r.ty), usize::from(r.connection_point.is_none()));
                if let Some(n) = own_by_type.get_mut(i) {
                    *n += 1;
                }
                let at = *group_of.entry((i, part_key(&line))).or_insert(d.own_parts.len());
                if at == d.own_parts.len() {
                    d.own_parts.push(OwnPart { positions: Vec::new(), bought: bought_as(doc, r.ty, line.clone(), None, [0, 0, 0]) });
                }
                if let Some(g) = d.own_parts.get_mut(at) {
                    g.positions.push(r.label.clone());
                    g.bought.spare += spare;
                    g.bought.drawn += 1 - spare;
                }
                last = Some(r.label.clone());
            }
            r.part = Some(Box::new(line));
        }
    }
    // Part data per type: strip, then project, then the registry's description.
    for (i, ty) in tt::TYPES.iter().enumerate() {
        let (dn, sp) = (drawn_by_type.get(i).copied().unwrap_or(0), spare_by_type.get(i).copied().unwrap_or(0));
        if dn + sp == 0 {
            continue;
        }
        let main = (ty.key == crate::symbols::StarterKey::TerminalBlock).then(|| clean(strip.description.as_ref())).flatten();
        d.types.push(bought_as(doc, ty, type_part(doc, &strip, ty), main, [dn, sp, own_by_type.get(i).copied().unwrap_or(0)]));
    }
    // Each row's position index, and the positions a new sheet starts at.
    let sheets_at: BTreeSet<&str> = typed.blocks().filter(|(_, b)| b.new_sheet).map(|(_, b)| b.label.as_str()).collect();
    let item_of: BTreeMap<&str, StripItemId> = typed.blocks().map(|(id, b)| (b.label.as_str(), id)).collect();
    let mut last: Option<String> = None;
    let mut n = 0usize;
    for r in &mut rows {
        r.item = item_of.get(r.label.as_str()).copied();
        if last.as_ref().is_some_and(|l| *l != r.label) {
            n += 1;
            r.new_sheet = sheets_at.contains(r.label.as_str());
        }
        last = Some(r.label.clone());
        d.pos_of_row.push(n);
    }
    // Jumper bars naming levels their positions lack (`level-missing`).
    let count_of: BTreeMap<&str, u32> = positions.iter().map(|p| (p.label.as_str(), p.ty.count())).collect();
    let order: Vec<String> = positions.iter().map(|p| p.label.clone()).collect();
    for (n, j) in &typed.jumper_bars {
        let mut items = Vec::new();
        for item in &typed.positions_of(j).0 {
            let missing = match &item.span() {
                ecad_model::connectivity::jumper_bars::Span::Levels { position, hi, .. } => count_of.get(position.as_str()).is_some_and(|c| hi > c),
                ecad_model::connectivity::jumper_bars::Span::Positions { level, .. } => {
                    let one = ecad_model::connectivity::jumper_bars::Positions(vec![item.clone()]);
                    one.select(&order).iter().any(|l| count_of.get(l.as_str()).is_some_and(|c| level > c))
                }
            };
            if missing {
                items.push(item.text());
            }
        }
        if !items.is_empty() {
            d.level_missing.push((*n, items));
        }
    }
    d.rows = rows;
    d.acc = crate::terminal_strips::accessories::strip_acc(doc, &typed, &d.rows);
    d.acc.lacking = crate::terminal_strips::rule::lacking(doc, c, &typed, &d.rows, &d.acc.jumper_bars);
    d.finish();
    d
}

/// One type's part line on strip device `strip`: feed-through's is the device's main part, over the strip's own
/// entry for it; any other type's is the strip's entry; each over the project's ([`ecad_model::objects::parts::PartLine::over`]).
pub fn type_part(
    doc: &Document, strip: &ecad_model::Device, ty: &crate::terminal_strips::terminal_blocks::BlockType,
) -> ecad_model::objects::parts::PartLine {
    let r = crate::terminal_strips::terminal_blocks::type_ref(ty);
    let mut line = strip.device_type.as_strip().and_then(|s| s.terminal_part(r)).cloned().unwrap_or_default();
    if ty.key == crate::symbols::StarterKey::TerminalBlock
        && let Some(main) = &strip.main
    {
        line = main.over(&line);
    }
    match doc.settings().strips.terminal_part(r) {
        Some(d) => line.over(d),
        None => line,
    }
}

/// What tells one part from another on the BOM, as one text.
fn part_key(l: &PartLine) -> String {
    let said = [l.manufacturer(), l.manufacturer_part_no(), l.supplier(), l.supplier_part_no(), l.description.as_ref().map(|d| d.as_str())];
    let on = l.on_bom.map(ecad_model::naming::words::Word::word);
    said.into_iter().chain([on, Some(l.pack_size.to_string().as_str())]).map(Option::unwrap_or_default).collect::<Vec<_>>().join("\u{1f}")
}

/// The BOM part data of `[drawn, spare, own]` positions of type `ty` bought as `line`; a description the line does not give
/// is `strip_says` (feed-through's: the strip's own), else the registry's.
fn bought_as(
    doc: &Document, ty: &'static crate::terminal_strips::terminal_blocks::BlockType, line: PartLine, strip_says: Option<String>,
    [drawn, spare, own]: [usize; 3],
) -> TypeCount {
    let manufacturer_part_no = clean(line.manufacturer_part_no());
    let manufacturer = clean(line.manufacturer());
    let supplier_part_no = clean(line.supplier_part_no());
    let supplier = clean(line.supplier());
    let part_says = clean(line.description.as_ref().map(|d| d.as_str()));
    let described = part_says.is_some();
    let own_description = part_says.or(strip_says);
    let worked = own_description.is_none().then(|| {
        let e = crate::defaults::terminal_blocks::description_entry(ty.key_word());
        e.map_or_else(|| Sentence::new(ty.name), |e| crate::language::setting(doc, e, Sentence::new, Sentence::subject))
    });
    let description = own_description.or_else(|| worked.as_ref().map(Sentence::english)).unwrap_or_default();
    TypeCount {
        ty,
        drawn,
        spare,
        each: Qty(line.count().0),
        manufacturer_part_no,
        manufacturer,
        supplier_part_no,
        supplier,
        description,
        worked,
        described,
        pack_size: line.pack_size.clone(),
        on_bom: line.on_bom,
        own,
        line,
    }
}

impl StripData {
    /// Its kept sheet count, from its rows and accessories.
    fn finish(&mut self) {
        (self.lines, self.breaks) = plan_lines(self);
    }
}
