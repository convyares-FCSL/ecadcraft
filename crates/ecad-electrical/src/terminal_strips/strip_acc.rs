//! What a strip's accessories and jumper bars come to in its plan: the accessories at each place, each jumper bar with its lane and the
//! terminals it joins, and what is bought for them. Worked out from the strip's typed data and the rows of its plan
//! ([`super::strip_model`]); what an accessory and a place are is in [`super::accessories`].
//!
//! # Semantics
//! - Part data: each [`StripPart`]'s part is the strip's over the project's ([`strip_part`]); a jumper bar's own part is over that. Bars per
//!   jumper bar `ceil(span / bar)`, bar from [`bar_of`]. Bars bought per part: each row (a run longer than a bar) whole, the shorter pieces
//!   cut from the rows' offcuts and then from new bars.
//! - Nothing here refuses because of a check; a jumper bar's missing positions and crossings are Checks rows.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars::{self, BarEnd};
use ecad_model::objects::devices::{GapItem, StripItemKind, StripPart, TerminalStrip};
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::parts::{DATASHEET, LINK, OnBom, PartLine};
use ecad_model::{DeviceId, Document};

use crate::checks::Sentence;
use crate::reports::Agreed;
use crate::reports::bom::Qty;
use crate::reports::same_text;
use crate::terminal_strips::accessories::{Acc, bar_of, marker_card_of, strip_part};
use crate::terminal_strips::strip_model::BlockRow;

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
    a.bar = bar_of(doc, strip, defaults);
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

/// How many bars jumper bar `n` of strip `c` takes.
pub fn bars(doc: &Document, c: DeviceId, n: u32) -> Option<usize> {
    crate::terminal_strips::checks::strip(doc, c)?.acc.jumper_bars.iter().find(|l| l.n == n).map(|l| l.bars)
}

/// The hover line of a jumper bar: `-X01 jumper bar 1-4 (4 positions, 1 bar JB-10)`.
pub fn hover(doc: &Document, c: DeviceId, n: u32) -> String {
    let data = crate::terminal_strips::checks::strip(doc, c);
    let data = data.as_ref();
    let tag = crate::devices::tags::tag_words(doc, c);
    let Some(l) = data.and_then(|d| d.acc.jumper_bars.iter().find(|l| l.n == n)) else { return format!("{tag} jumper bar {n}") };
    let bars = if l.bars == 1 { "1 bar".to_string() } else { format!("{} bars", l.bars) };
    let part = l.manufacturer_part_no().map_or_else(String::new, |p| format!(" {p}"));
    // The level a jumper bar runs on (`level N`) when its strip has levels.
    let level = match (l.level, data) {
        (Some(n), Some(d)) => d.rows.iter().find(|r| r.level == n && r.ty.multi()).map(|r| format!("level {}, ", r.level_name)),
        (None, _) => Some("levels of one position, ".to_string()),
        _ => None,
    };
    format!("{tag} jumper bar {} ({}{} positions, {bars}{part})", l.text, level.unwrap_or_default(), l.labels.len())
}
