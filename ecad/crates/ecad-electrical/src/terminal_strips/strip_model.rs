//! The strip model: a strip's rows and accessories as derived from the drawing,
//! and [`Strips`], the set kept with the report models and its update map.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::derive::Place;
use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, End, PageId, Pt, RepresentationId, WireId};

use super::*;
use crate::checks::{Fill, Sentence};
use crate::reports::PageCx;
use crate::reports::kept::ReportModels;

/// One conductor on one clamp of a terminal.
#[derive(Debug, Clone, PartialEq)]
pub struct SideCell {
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
    /// The far end's component (a device or a continuation).
    pub far: Option<DeviceId>,
}

impl SideCell {
    /// The wire number as every terminal plan shows it: empty where none is due, `None` where one is missing.
    pub fn number_shown(&self) -> Option<String> {
        self.wire.clone().or_else(|| (!self.takes_number).then(String::new))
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

/// One row of a strip's plan: one level of a position (a one-level position is
/// one row).
#[derive(Debug, Clone, PartialEq)]
pub struct BlockRow {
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
    /// The potential each clamp's net carries (clamp 1, clamp 2), as one text; several joined in one net are all named.
    pub potentials: [Option<String>; 2],
    /// The internal bridge group of the position's type this level is in (1…).
    pub internal_bridge: Option<usize>,
    /// The conductors on each clamp: `clamps[0]` is clamp 1. As many entries as the level's highest clamp drawn.
    pub clamps: Vec<Vec<SideCell>>,
    /// The wire bridges it is on, clamp 1's first; at most one unless the terminal breaks the net.
    pub bridges: Vec<RowBridge>,
    pub place: Option<Place>,
    pub go: Option<(PageId, Pt)>,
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

    /// Whether the position's type breaks the net (disconnect, fuse).
    pub fn breaks(&self) -> bool {
        self.ty.breaks
    }

    /// The conductors on clamp `n` (from 1); empty for a clamp the level does not have.
    pub fn clamp(&self, n: usize) -> &[SideCell] {
        n.checked_sub(1).and_then(|i| self.clamps.get(i)).map_or(&[], Vec::as_slice)
    }

    /// The bridges the row is on: each one's group, and where the terminal breaks the net the clamps its wires land on
    /// (`2`; `1+2` for one on both).
    pub fn bridge_clamps(&self) -> impl Iterator<Item = (usize, Option<String>)> + '_ {
        let clamps = |b: &RowBridge| b.clamps.iter().map(ToString::to_string).collect::<Vec<_>>().join("+");
        self.bridges.iter().map(move |b| (b.group, self.breaks().then(|| clamps(b))))
    }

    /// The lines the row takes in a plan: its most conductors on one clamp, at least 1.
    pub fn lines(&self) -> usize {
        self.clamps.iter().map(Vec::len).max().unwrap_or(0).max(1)
    }

    fn blank(label: String, ty: &'static crate::terminal_strips::terminal_blocks::BlockType, level: u32, level_name: String) -> BlockRow {
        BlockRow {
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
            bridges: Vec::new(),
            place: None,
            go: None,
        }
    }
}

/// One terminal type on a strip: positions drawn and spare, and its BOM part data.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeCount {
    pub ty: &'static crate::terminal_strips::terminal_blocks::BlockType,
    pub drawn: usize,
    pub spare: usize,
    pub part_number: Option<String>,
    pub maker: Option<String>,
    /// Read at the level its part number came from.
    pub article_number: Option<String>,
    pub supplier: Option<String>,
    pub description: String,
    /// The words of `description`, when ECAD worked them out: they print in the drawing language.
    pub worked: Option<Sentence>,
    /// Whether `description` is the part's own words, not the strip's or a default.
    pub described: bool,
    /// The sizes it is sold in.
    pub packs: ecad_model::objects::bom::PackSizes,
    /// Where the BOM lists it, when that was chosen.
    pub on_bom: Option<ecad_model::objects::parts::OnBom>,
}

impl TypeCount {
    /// BOM quantity: positions, drawn and spare.
    pub fn qty(&self) -> usize {
        self.drawn + self.spare
    }

    /// Whether it is on the BOM: some positions, and a part that names something to buy (a maker, part number,
    /// supplier or order code).
    pub fn on_bom(&self) -> bool {
        self.qty() > 0 && (self.maker.is_some() || self.part_number.is_some() || self.supplier.is_some() || self.article_number.is_some())
    }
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
    pub part_number: Option<String>,
    pub maker: Option<String>,
    pub description: Option<String>,
    /// Terminals drawn with a label an earlier one has: (label, the second terminal); a level
    /// drawn twice (`level-twice`).
    pub twice: Vec<(String, ConnectionPointId)>,
    /// Levels drawn with fewer than two clamps (label shown, its terminal): a Checks error each.
    pub one_clamp: Vec<(String, ConnectionPointId)>,
    /// Positions and their BOM part data per type, in catalogue order (types with
    /// positions only).
    pub types: Vec<TypeCount>,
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
    /// Lines of its terminal plan section (its heading first) and rows of its BOM: kept with the strip, so
    /// sheet counts never walk the rows ([`StripData::sheets`]).
    pub lines: usize,
    pub bom_rows: usize,
    /// The accessories placed and the jumper bars.
    pub acc: crate::terminal_strips::accessories::StripAcc,
    /// What this strip's rows read, for the update map.
    wires: BTreeSet<WireId>,
    far: BTreeSet<DeviceId>,
    pages: BTreeSet<PageId>,
    cables: BTreeSet<CableId>,
}

impl StripData {
    /// Sheets of its terminal plan section at `per` lines a sheet: its heading is repeated on each sheet.
    #[must_use]
    pub fn sheets(&self, per: usize) -> usize {
        self.lines.saturating_sub(1).div_ceil(per.saturating_sub(1).max(1)).max(1)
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
    pub(crate) fn gap_words(&self, acc: crate::terminal_strips::accessories::Acc) -> Sentence {
        match acc {
            crate::terminal_strips::accessories::Acc::StripLabel => Sentence::new("strip label {strip}").with("strip", self.tag.as_str()),
            _ => Sentence::new(acc.words()),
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

    /// Its Checks rows: (`terminal-block-twice` errors, `too-many-terminal-blocks` and `position-mixed`
    /// warnings).
    pub fn check_rows(&self) -> (usize, usize) {
        (
            self.twice.len(),
            self.over_offer().len() + self.mixed.len() + self.level_missing.len() + usize::from(self.unknown_types > 0) + self.acc.warnings(),
        )
    }

    /// Which of its own fields it leaves blank (the Checks list's `required-blank` counts), in
    /// [`BLANK_FIELDS`] order: its offer; a terminal manufacturer, part number, supplier or order code of any
    /// type it has (on a strip with a tag only); a level of a multi-level position
    /// with no label of its own.
    pub fn blanks(&self) -> [bool; 6] {
        let part = |f: fn(&TypeCount) -> bool| self.tagged && self.types.iter().any(f);
        [
            self.offer.is_none(),
            part(|t| t.maker.is_none()),
            part(|t| t.part_number.is_none()),
            part(|t| t.supplier.is_none()),
            part(|t| t.article_number.is_none()),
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
        fn gap<'a>(out: &mut Vec<PlanItem<'a>>, on: bool, g: &'a str, items: &[crate::terminal_strips::accessories::Acc]) {
            if on {
                out.extend(items.iter().map(|a| PlanItem::Gap { gap: g, acc: *a }));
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
    Gap { gap: &'a str, acc: crate::terminal_strips::accessories::Acc },
    /// A position (its index in [`StripData::rows`]).
    Block(usize, &'a BlockRow),
}

/// The strip fields [`StripData::blanks`] reads, in its order.
pub const BLANK_FIELDS: [ecad_model::objects::fields::FieldId; 6] = {
    use ecad_model::objects::fields::FieldId as F;
    [F::StripOffer, F::StripMaker, F::StripNumber, F::StripSupplier, F::StripOrderCode, F::StripLevelLabel]
};

/// The strips of a project (see the module's update map).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Strips {
    pub strips: BTreeMap<DeviceId, StripData>,
    by_conductor: BTreeMap<WireId, BTreeSet<DeviceId>>,
    by_far: BTreeMap<DeviceId, BTreeSet<DeviceId>>,
    by_page: BTreeMap<PageId, BTreeSet<DeviceId>>,
    by_cable: BTreeMap<CableId, BTreeSet<DeviceId>>,
    /// The strips reading each project `strip_*` key (no value of their own).
    inherits: BTreeMap<String, BTreeSet<DeviceId>>,
    /// Placed accessories with no part number, over every strip (one info row).
    pub acc_no_part: usize,
    /// The fuse terminal devices (the `fuse-device` Info row).
    pub fuse_devices: BTreeSet<DeviceId>,
    /// How many strips the last update recomputed (tests, bench).
    pub last_work: usize,
    /// Kept totals: BOM rows per location.
    pub bom_rows: BTreeMap<Option<String>, usize>,
    /// Kept Checks rows of the strips (for the badge): `terminal-block-twice` errors and
    /// `too-many-terminal-blocks` warnings.
    pub check_errors: usize,
    pub check_warnings: usize,
    /// Bumped by an update that changed a strip, and the value at each strip's last change: what
    /// a copy of the plan (Reports ▸ Terminals) is keyed on.
    pub revision: u64,
    changed_at: BTreeMap<DeviceId, u64>,
    /// The strips whose data the last update changed (added, removed or different): what a shown
    /// terminal plan page depends on.
    pub last_changed: BTreeSet<DeviceId>,
}

fn add_to<K: Ord + Clone>(map: &mut BTreeMap<K, BTreeSet<DeviceId>>, keys: &BTreeSet<K>, c: DeviceId) {
    for k in keys {
        map.entry(k.clone()).or_default().insert(c);
    }
}

fn remove_from<K: Ord + Clone>(map: &mut BTreeMap<K, BTreeSet<DeviceId>>, keys: &BTreeSet<K>, c: DeviceId) {
    for k in keys {
        if let Some(set) = map.get_mut(k) {
            set.remove(&c);
            if set.is_empty() {
                map.remove(k);
            }
        }
    }
}

/// What a recompute of the strips needs to know beyond the document.
pub struct StripScope<'a> {
    pub devices: &'a BTreeSet<DeviceId>,
    pub wires: &'a BTreeSet<WireId>,
    pub cables: &'a BTreeSet<CableId>,
    pub pages: &'a BTreeSet<PageId>,
    /// Project registry keys (`terminal_block.*`) that changed.
    pub project_keys: &'a BTreeSet<String>,
}

impl Strips {
    /// Every strip, from scratch.
    pub fn build(doc: &Document, o: &ReportModels, cx: &PageCx) -> Strips {
        let mut s = Strips::default();
        for c in doc.devices().keys() {
            if strip_of(doc, *c).is_some() {
                s.set(doc, *c, o, cx);
            }
            if fuse_terminal_block_of(doc, *c).is_some() {
                s.fuse_devices.insert(*c);
            }
        }
        s
    }

    /// The strips that read project key `key` (no value of their own).
    pub fn inheriting(&self, key: &str) -> Vec<DeviceId> {
        self.inherits.get(key).map(|s| s.iter().copied().collect()).unwrap_or_default()
    }

    /// Keep the fuse terminal devices among `devices` (the ops' devices) up to date.
    /// Returns whether the set changed.
    pub fn note_devices(&mut self, doc: &Document, devices: &BTreeSet<DeviceId>) -> bool {
        let mut changed = false;
        for c in devices {
            changed |= if fuse_terminal_block_of(doc, *c).is_some() { self.fuse_devices.insert(*c) } else { self.fuse_devices.remove(c) };
        }
        changed
    }

    /// The strips `scope` touches, before recomputing.
    pub fn touched(&self, doc: &Document, scope: &StripScope<'_>) -> BTreeSet<DeviceId> {
        let mut out = BTreeSet::new();
        for c in scope.devices {
            if self.strips.contains_key(c) || strip_of(doc, *c).is_some() {
                out.insert(*c);
            }
            out.extend(self.by_far.get(c).into_iter().flatten().copied());
        }
        let mut wires: BTreeSet<WireId> = scope.wires.clone();
        for k in scope.cables {
            out.extend(self.by_cable.get(k).into_iter().flatten().copied());
            if let Some(cab) = doc.cables().get(k) {
                wires.extend(cab.cores.iter().filter_map(|m| m.wire()));
            }
        }
        for w in &wires {
            out.extend(self.by_conductor.get(w).into_iter().flatten().copied());
            if let Some(cond) = doc.wires().get(w) {
                out.extend(cond.ends.iter().filter_map(|t| strip_of_connection_point(doc, *t)));
            }
        }
        for p in scope.pages {
            out.extend(self.by_page.get(p).into_iter().flatten().copied());
        }
        // A project level separator or level names relabel the strips inheriting them.
        for k in scope.project_keys.iter().filter(|k| crate::defaults::terminal_blocks::is_label_key(k)) {
            out.extend(self.inherits.get(k).into_iter().flatten().copied());
        }
        out
    }

    /// The strips reading a changed project registry key (no value of their own), or what changed of the strip
    /// defaults (`defaults`: before and after, [`crate::terminal_strips::parts::defaults_reach`]), not already in
    /// `full`: only their accessories need recomputing.
    pub fn touched_acc(
        &self, doc: &Document, project_keys: &BTreeSet<String>,
        defaults: Option<&(ecad_model::objects::devices::StripDefaults, ecad_model::objects::devices::StripDefaults)>, full: &BTreeSet<DeviceId>,
    ) -> BTreeSet<DeviceId> {
        let mut out: BTreeSet<DeviceId> =
            project_keys.iter().flat_map(|k| self.inherits.get(k).into_iter().flatten().copied()).filter(|c| !full.contains(c)).collect();
        if let Some((before, after)) = defaults {
            out.extend(self.strips.keys().copied().filter(|c| {
                !full.contains(c)
                    && self
                        .strips
                        .get(c)
                        .is_some_and(|d| crate::terminal_strips::parts::defaults_reach(doc, *c, d.types.iter().map(|t| t.ty), before, after))
            }));
        }
        out
    }

    /// Recompute only the accessories of `which` (a project default changes
    /// part data, never terminal rows). Adds to [`Strips::last_changed`] and `last_work`.
    pub fn recompute_acc(&mut self, doc: &Document, which: &BTreeSet<DeviceId>) {
        let mut changed = false;
        for c in which {
            let Some(old) = self.strips.get(c) else { continue };
            let Some(strip) = doc.devices().get(c) else { continue };
            let typed = strip.device_type.as_strip().cloned().unwrap_or_default();
            let mut acc = crate::terminal_strips::accessories::strip_acc(doc, &typed, &old.rows);
            // A project part or description default reaches the type rows too.
            let mut d = old.clone();
            acc.inherits.extend(d.refresh_types(doc, strip));
            // The level label keys a strip inherits are not this pass's (they rebuild the strip).
            acc.inherits.extend(old.acc.inherits.iter().filter(|k| crate::defaults::terminal_blocks::is_label_key(k)).cloned());
            if acc == old.acc && d.types == old.types {
                continue;
            }
            d.acc = acc;
            d.finish();
            self.remove(*c);
            self.insert(*c, d);
            self.last_changed.insert(*c);
            changed = true;
        }
        if changed {
            self.revision += 1;
            for c in which.iter().filter(|c| self.last_changed.contains(c)) {
                self.changed_at.insert(*c, self.revision);
            }
        }
        self.last_work += which.len();
    }

    /// Recompute `which` on `doc`.
    pub fn recompute(&mut self, doc: &Document, which: &BTreeSet<DeviceId>, o: &ReportModels, cx: &PageCx) {
        self.last_changed.clear();
        for c in which {
            let before = self.strips.get(c).cloned();
            self.set(doc, *c, o, cx);
            if self.strips.get(c) != before.as_ref() {
                self.last_changed.insert(*c);
            }
        }
        if !self.last_changed.is_empty() {
            self.revision += 1;
            for c in &self.last_changed {
                self.changed_at.insert(*c, self.revision);
            }
        }
        self.last_work = which.len();
    }

    fn remove(&mut self, c: DeviceId) {
        let Some(old) = self.strips.remove(&c) else { return };
        let (er, wa) = old.check_rows();
        self.check_errors = self.check_errors.saturating_sub(er);
        self.check_warnings = self.check_warnings.saturating_sub(wa);
        if let Some(n) = self.bom_rows.get_mut(&old.location) {
            *n = n.saturating_sub(old.bom_rows);
            if *n == 0 {
                self.bom_rows.remove(&old.location);
            }
        }
        remove_from(&mut self.by_conductor, &old.wires, c);
        remove_from(&mut self.by_far, &old.far, c);
        remove_from(&mut self.by_page, &old.pages, c);
        remove_from(&mut self.by_cable, &old.cables, c);
        remove_from(&mut self.inherits, &old.acc.inherits, c);
        self.acc_no_part = self.acc_no_part.saturating_sub(old.acc.no_part);
    }

    fn set(&mut self, doc: &Document, c: DeviceId, o: &ReportModels, cx: &PageCx) {
        self.remove(c);
        if strip_of(doc, c).is_none() {
            return;
        }
        let d = strip_data(doc, c, o, cx);
        self.insert(c, d);
    }

    fn insert(&mut self, c: DeviceId, d: StripData) {
        add_to(&mut self.by_conductor, &d.wires, c);
        add_to(&mut self.by_far, &d.far, c);
        add_to(&mut self.by_page, &d.pages, c);
        add_to(&mut self.by_cable, &d.cables, c);
        add_to(&mut self.inherits, &d.acc.inherits, c);
        self.acc_no_part += d.acc.no_part;
        let (er, wa) = d.check_rows();
        self.check_errors += er;
        self.check_warnings += wa;
        if d.bom_rows > 0 {
            *self.bom_rows.entry(d.location.clone()).or_default() += d.bom_rows;
        }
        self.strips.insert(c, d);
    }

    /// How many strips leave each of [`BLANK_FIELDS`] blank.
    pub fn blank_counts(&self) -> [usize; 6] {
        let mut n = [0; 6];
        for d in self.strips.values() {
            for (c, b) in n.iter_mut().zip(d.blanks()) {
                *c += usize::from(b);
            }
        }
        n
    }

    /// The strips sorted by tag naturally.
    pub fn sorted(&self) -> Vec<&StripData> {
        let mut v: Vec<&StripData> = self.strips.values().collect();
        v.sort_by(|a, b| crate::locations::natural_key(&a.tag).cmp(&crate::locations::natural_key(&b.tag)).then(a.component.cmp(&b.component)));
        v
    }

    /// Whether `other` holds the same strips and indexes (verify mode: the kept model against a
    /// rebuild).
    pub fn same_as(&self, other: &Strips) -> bool {
        self.strips == other.strips
            && self.by_conductor == other.by_conductor
            && self.by_far == other.by_far
            && self.by_page == other.by_page
            && self.by_cable == other.by_cable
            && self.inherits == other.inherits
            && self.acc_no_part == other.acc_no_part
            && self.fuse_devices == other.fuse_devices
            && self.check_errors == other.check_errors
            && self.check_warnings == other.check_warnings
            && self.bom_rows == other.bom_rows
    }

    /// The revision at which strip `c` last changed (0: not since the build); with `None`, the
    /// revision of any strip's change.
    pub fn changed_at(&self, c: Option<DeviceId>) -> u64 {
        match c {
            Some(c) => self.changed_at.get(&c).copied().unwrap_or(0),
            None => self.revision,
        }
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
fn potential_at(doc: &Document, t: ConnectionPointId) -> Option<String> {
    let conn = doc.connectivity();
    let net = conn.net(conn.net_of_connection_point(t)?)?;
    let w = &doc.settings().wiring;
    let mut names: BTreeSet<String> = net.potentials.keys().map(|id| w.potential_name(*id)).collect();
    names.extend(ecad_model::connectivity::wiring::net_potential(doc, net).name);
    (!names.is_empty()).then(|| names.into_iter().collect::<Vec<_>>().join(" + "))
}

fn clean(v: Option<impl AsRef<str>>) -> Option<String> {
    v.map(|s| s.as_ref().trim().to_string()).filter(|s| !s.is_empty())
}

/// The spare positions offer `off` gives a strip whose drawn positions are `drawn` (label and type), in number order
/// per type: the numbers 1…n no drawn position has, given to the offer's types in its order (feed-through first). An
/// offer with no type codes gives its PE spares after the last drawn PE terminal.
pub(crate) fn spare_positions(
    off: &Offer, drawn: &[(&str, &'static crate::terminal_strips::terminal_blocks::BlockType)],
) -> Vec<(u32, &'static crate::terminal_strips::terminal_blocks::BlockType)> {
    use crate::terminal_strips::terminal_blocks as tt;
    let taken: BTreeSet<&str> = drawn.iter().map(|(l, _)| *l).collect();
    let mut free = (1..=off.positions).filter(|n| !taken.contains(n.to_string().as_str()));
    let of_type = |ty: &tt::BlockType| drawn.iter().filter(|(_, t)| std::ptr::eq(*t, ty)).count();
    if off.counts_together(drawn.iter().map(|(_, t)| *t)) {
        // With no type codes: the PE spares follow the last drawn PE terminal; feed-through the rest.
        let (ft, pe) = (tt::feedthrough(), tt::by_key(crate::symbols::StarterKey::TerminalBlockPe).unwrap_or_else(tt::feedthrough));
        let spare: Vec<u32> = free.collect();
        let pe_wanted = (off.pe as usize).saturating_sub(of_type(pe)).min(spare.len());
        let last_pe = drawn.iter().filter(|(_, t)| std::ptr::eq(*t, pe)).filter_map(|(l, _)| l.parse::<u32>().ok()).max().unwrap_or(0);
        let mut pe_set: BTreeSet<u32> = spare.iter().copied().filter(|n| *n > last_pe).take(pe_wanted).collect();
        for n in spare.iter().rev() {
            if pe_set.len() >= pe_wanted {
                break;
            }
            pe_set.insert(*n);
        }
        return spare.into_iter().map(|n| (n, if pe_set.contains(&n) { pe } else { ft })).collect();
    }
    let mut out = Vec::new();
    for ty in &tt::TYPES {
        let want = (off.of(ty) as usize).saturating_sub(of_type(ty));
        out.extend(free.by_ref().take(want).map(|n| (n, ty)));
    }
    out
}

/// One strip's data on `doc`.
fn strip_data(doc: &Document, c: DeviceId, o: &ReportModels, cx: &PageCx) -> StripData {
    use crate::terminal_strips::terminal_blocks as tt;
    // Each cable type's core colours, read once per cable.
    let mut type_colours: BTreeMap<CableId, Vec<String>> = BTreeMap::new();
    let strip = doc.devices().get(&c).cloned().unwrap_or_default();
    let props = &strip.properties;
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
        part_number: clean(strip.part_number()),
        maker: clean(strip.manufacturer()),
        description: clean(strip.description.as_ref()),
        drawn: 0,
        drawn_pe: 0,
        spare: 0,
        spare_pe: 0,
        rows: Vec::new(),
        twice: Vec::new(),
        one_clamp: Vec::new(),
        types: Vec::new(),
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
        bom_rows: 0,
        acc: crate::terminal_strips::accessories::StripAcc::default(),
        wires: BTreeSet::new(),
        far: BTreeSet::new(),
        pages: BTreeSet::new(),
        cables: BTreeSet::new(),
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
    let mut inherits: BTreeSet<String> = BTreeSet::new();
    let own = |k: &str| props.get(k).is_some_and(|v| !v.trim().is_empty());
    // The conductors on one terminal, under the clamp it is.
    let mut cells = |t: ConnectionPointId, row: &mut BlockRow, d: &mut StripData| {
        let clamp = usize::from(tt::level_of(doc, t).1.max(1));
        if row.clamps.len() < clamp {
            row.clamps.resize_with(clamp, Vec::new);
        }
        for (w, end) in doc.ends_at(t) {
            d.wires.insert(w);
            let Some(cond) = doc.wires().get(&w) else { continue };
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
            if let Some(f) = far {
                d.far.insert(f);
            }
            let cable = doc.cables_of(w).into_iter().next().map(|k| {
                d.cables.insert(k);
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
                conductor: Some(w),
                target,
                wire: row_of.and_then(|r| r.wire_number.clone()),
                takes_number: row_of.is_none_or(|r| r.takes_number),
                cable,
                core,
                colour,
                far,
            };
            if let Some(v) = row.clamps.get_mut(clamp - 1) {
                v.push(cell);
            }
        }
        // A line that lands on this clamp and ends in a continuation with no counterpart carries no wire: the
        // clamp still names where it goes, by the continuation's name. A counterpart's reference (a wire) wins.
        for r in doc.routes_at(t) {
            if ecad_model::connectivity::wire_order::wire_of_route(doc, r).is_some() {
                continue;
            }
            let Some(route) = doc.routes().get(&r) else { continue };
            let Some(far) = route.ends.iter().filter_map(|e| e.point()).find(|p| *p != t) else { continue };
            let Some(a) = doc.connection_points().get(&far).and_then(|p| p.owner.aid()) else { continue };
            let name = crate::continuations::display_name(doc, a);
            if name.is_empty() {
                continue;
            }
            let cell = SideCell {
                conductor: None,
                target: Some(format!("{name} >")),
                wire: None,
                takes_number: true,
                cable: None,
                core: None,
                colour: None,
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
        if ty.multi() {
            if !own(crate::defaults::terminal_blocks::SEPARATOR.key) {
                inherits.insert(crate::defaults::terminal_blocks::SEPARATOR.key.to_string());
            }
            if let Some(e) = crate::defaults::terminal_blocks::levels_entry(ty.key_word())
                && !own(e.key)
            {
                inherits.insert(e.key.to_string());
            }
        }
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
                if let Some(p) = page {
                    d.pages.insert(p);
                }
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
                    cells(*x, &mut row, &mut d);
                }
                // A level needs two clamps: one drawn with fewer is an error, not a guess.
                let drawn_clamps: BTreeSet<u8> = points.iter().map(|x| tt::level_of(doc, *x).1).collect();
                if drawn_clamps.len() < 2 {
                    d.one_clamp.push((row.shown.clone(), t));
                }
                for x in &points {
                    let clamp = usize::from(tt::level_of(doc, *x).1.max(1)) - 1;
                    if let Some(p) = row.potentials.get_mut(clamp).filter(|p| p.is_none()) {
                        *p = potential_at(doc, *x);
                    }
                }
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
    // Spare positions: labels 1…n no drawn position has, given to the offer's types in its
    // order (feed-through first), each with its type's levels.
    let mut spare_by_type: [usize; tt::TYPE_COUNT] = [0; tt::TYPE_COUNT];
    if let Some(off) = d.offer {
        let at: Vec<(&str, &'static tt::BlockType)> = positions.iter().map(|p| (p.label.as_str(), p.ty)).collect();
        for (n, ty) in spare_positions(&off, &at) {
            // Spare multi-level positions read the separator and level names too.
            if ty.multi() {
                if !own(crate::defaults::terminal_blocks::SEPARATOR.key) {
                    inherits.insert(crate::defaults::terminal_blocks::SEPARATOR.key.to_string());
                }
                if let Some(e) = crate::defaults::terminal_blocks::levels_entry(ty.key_word())
                    && !own(e.key)
                {
                    inherits.insert(e.key.to_string());
                }
            }
            let names = names_of.entry(ty.key).or_insert_with(|| tt::level_names(doc, c, ty));
            for lvl in 1..=ty.count() {
                let name = names.get(usize::try_from(lvl - 1).unwrap_or(0)).cloned().unwrap_or_else(|| lvl.to_string());
                let mut r = BlockRow::blank(n.to_string(), ty, lvl, name.clone());
                r.shown = if ty.multi() { format!("{n}{separator}{name}") } else { n.to_string() };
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
    // Part data per type: strip, then project, then the registry's description.
    for (i, ty) in tt::TYPES.iter().enumerate() {
        let (dn, sp) = (drawn_by_type.get(i).copied().unwrap_or(0), spare_by_type.get(i).copied().unwrap_or(0));
        if dn + sp == 0 {
            continue;
        }
        d.types.push(type_parts(doc, &strip, ty, dn, sp, &mut inherits));
    }
    // Each row's position index.
    let mut n = 0usize;
    for (i, r) in rows.iter().enumerate() {
        if i > 0 && rows.get(i - 1).is_some_and(|p| p.label != r.label) {
            n += 1;
        }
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
    d.acc.inherits.extend(inherits);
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

/// One type's BOM part data on `strip` ([`type_part`]); a description none of them gives is feed-through's device
/// description, else the registry's (recorded in `inherits`).
fn type_parts(
    doc: &Document, strip: &ecad_model::Device, ty: &'static crate::terminal_strips::terminal_blocks::BlockType, drawn: usize, spare: usize,
    inherits: &mut BTreeSet<String>,
) -> TypeCount {
    let line = type_part(doc, strip, ty);
    let part_number = clean(line.part_number());
    let maker = clean(line.maker());
    let article_number = clean(line.order_code());
    let supplier = clean(line.supplier());
    let part_says = clean(line.description.as_ref().map(|d| d.as_str()));
    let described = part_says.is_some();
    let own_description =
        part_says.or_else(|| if ty.key == crate::symbols::StarterKey::TerminalBlock { clean(strip.description.as_ref()) } else { None });
    let worked = own_description.is_none().then(|| {
        let e = crate::defaults::terminal_blocks::description_entry(ty.key_word());
        if let Some(e) = e {
            inherits.insert(e.key.to_string());
        }
        e.map_or_else(|| Sentence::new(ty.name), |e| crate::language::setting(doc, e, Sentence::new, Sentence::subject))
    });
    let description = own_description.or_else(|| worked.as_ref().map(Sentence::english)).unwrap_or_default();
    TypeCount {
        ty,
        drawn,
        spare,
        part_number,
        maker,
        article_number,
        supplier,
        description,
        worked,
        described,
        packs: line.packs,
        on_bom: line.on_bom,
    }
}

impl StripData {
    /// Its kept sheet and BOM row counts, from its rows and accessories.
    fn finish(&mut self) {
        self.lines = plan_lines(self);
        self.bom_rows = self.types.iter().filter(|t| t.on_bom()).count() + self.acc.bom.len();
    }

    /// Recompute its part data per type (a project default changed).
    fn refresh_types(&mut self, doc: &Document, strip: &ecad_model::Device) -> BTreeSet<String> {
        let mut inherits = BTreeSet::new();
        for t in &mut self.types {
            *t = type_parts(doc, strip, t.ty, t.drawn, t.spare, &mut inherits);
        }
        inherits
    }
}
