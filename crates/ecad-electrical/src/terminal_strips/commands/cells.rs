//! Terminals as cells: the columns a copy of a strip's terminals has beside the number, the type and the part, which
//! `strippaste` reads back.
//!
//! # Semantics
//! - A row is one terminal. **Level labels** are its own labels only, a line each (`1=24V`); **Jumper bars** the number of
//!   each bar it is on, written as an end is (`1`, `1.2` on level 2, `1.2/2` on its clamp 2); **Accessories** a marker on it and
//!   what stands after it. The rows `start` and `end` hold what opens and closes the strip.
//! - Terminals with the same jumper bar number are joined: a bar goes on with the ends copied, when there are two or more.
//! - Its wires, its pages and its place on the panel are not among them.
//!
//! O(the strip's items + the rows).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_model::connectivity::jumper_bars::{BarEnd, JumperBar, MAX_JUMPER_BAR};
use ecad_model::objects::devices::{
    BlockFunction, Fuse, LevelLabel, StripItem, StripItemKind, TerminalBlock, TerminalNumbering, TerminalStrip, reading::read_fuse,
};
use ecad_model::{DeviceId, Document, IdAllocator, StripItemId, Word};

use super::accessories::{JUMPER_BARS_FULL, next_jumper_bar};
use super::edit::Held;
use crate::error::CmdError;
use crate::terminal_strips::accessories::{Acc, MAX_ITEMS, Spot};
use crate::terminal_strips::items;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType};

/// The rows of the accessories that open and close the strip.
pub(super) const START: &str = "start";
pub(super) const END: &str = "end";

/// A column beside the number, the type and the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Extra {
    Rating,
    LevelLabels,
    Numbering,
    JumperBars,
    Accessories,
}

impl Extra {
    /// Each with its heading.
    const ALL: [(Extra, &'static str); 5] = [
        (Extra::Rating, "Rating"),
        (Extra::LevelLabels, "Level labels"),
        (Extra::Numbering, "Numbering"),
        (Extra::JumperBars, "Jumper bars"),
        (Extra::Accessories, "Accessories"),
    ];

    /// The column `heading` heads, as [`crate::lists::columns::plain`] writes it.
    pub(super) fn headed(heading: &str) -> Option<Extra> {
        Extra::ALL.into_iter().find(|(_, h)| crate::lists::columns::plain(h) == heading).map(|(e, _)| e)
    }
}

/// One cell, quoted when it holds what parts the cells or the rows.
fn cell(text: &str) -> String {
    if text.contains(['\t', '"', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.to_string() }
}

/// The terminals `labels` of strip `c` as the rows `strippaste` reads, a heading row first; `closing` are the accessories
/// that open (`start`) and close (`end`) the strip to take along. `None` when there is nothing to take.
///
/// # Example
/// ```text
/// Terminal  Type  …  Jumper bars  Accessories
/// 1         pe       1            end_plate
/// 2                  1            marker
/// ```
pub fn copied(doc: &Document, c: DeviceId, labels: &[String], closing: &[(String, Acc)]) -> Option<String> {
    let strip = crate::terminal_strips::strip_of(doc, c)?;
    let held = Held::of(doc, c);
    let types: HashMap<&str, &'static BlockType> = held.drawn.iter().chain(&held.spare).map(|(l, t)| (l.as_str(), *t)).collect();
    let blocks: HashMap<&str, (StripItemId, &TerminalBlock)> = strip.blocks().map(|(id, b)| (b.label.as_str(), (id, b))).collect();
    let picked: BTreeSet<StripItemId> = labels.iter().filter_map(|l| blocks.get(l.as_str())).map(|(id, _)| *id).collect();
    let mut bars: BTreeMap<StripItemId, Vec<String>> = BTreeMap::new();
    let on_picked = |j: &JumperBar| j.ends.iter().filter(|e| picked.contains(&e.item)).copied().collect::<Vec<_>>();
    let taken = strip.jumper_bars.values().map(on_picked).filter(|ends| ends.len() > 1);
    for (n, ends) in (1u32..).zip(taken) {
        for e in ends {
            bars.entry(e.item).or_default().push(tt::jumper_bar_end(&n.to_string(), u32::from(e.level), Some(e.clamp)));
        }
    }
    let after = items::after_blocks(strip);
    let mut out = String::new();
    let mut line = |cells: [String; 11]| {
        out += &cells.map(|t| cell(&t)).join("\t");
        out += "\r\n";
    };
    let headed = Extra::ALL.map(|(_, h)| h);
    let part = ["Manufacturer", "Manufacturer Part No", "Supplier", "Supplier Part No"];
    let mut headings = ["Terminal", "Type"].into_iter().chain(part).chain(headed).map(str::to_string);
    line(std::array::from_fn(|_| headings.next().unwrap_or_default()));
    let words = |v: &[Acc]| v.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    let mut rows = 0;
    for (gap, before) in [(START, true), (END, false)] {
        if !before {
            for l in labels {
                let Some(ty) = types.get(l.as_str()) else { continue };
                let (id, b) = blocks.get(l.as_str()).map_or((None, None), |(id, b)| (Some(*id), Some(*b)));
                let own = b.and_then(|b| b.part.as_deref());
                let said = |t: Option<&str>| t.unwrap_or_default().to_string();
                let mut with = if b.is_some_and(|b| b.marker) { vec![Acc::Marker] } else { Vec::new() };
                with.extend(id.and_then(|id| after.get(&id)).into_iter().flatten().cloned());
                line([
                    l.clone(),
                    ty.type_word(),
                    said(own.and_then(|p| p.manufacturer())),
                    said(own.and_then(|p| p.manufacturer_part_no())),
                    said(own.and_then(|p| p.supplier())),
                    said(own.and_then(|p| p.supplier_part_no())),
                    strip.fuse_rating(l).unwrap_or_default(),
                    b.map(|b| b.levels.iter().map(|(n, t)| format!("{n}={t}")).collect::<Vec<_>>().join("\n")).unwrap_or_default(),
                    said(b.and_then(|b| b.numbering).map(Word::word)),
                    id.and_then(|id| bars.get(&id)).map(|v| v.join(", ")).unwrap_or_default(),
                    words(&with),
                ]);
                rows += 1;
            }
        }
        let these: Vec<Acc> = closing.iter().filter(|(g, _)| g == gap).map(|(_, a)| a.clone()).collect();
        if !these.is_empty() {
            let mut cells: [String; 11] = std::array::from_fn(|_| String::new());
            cells[0] = gap.to_string();
            cells[10] = words(&these);
            line(cells);
            rows += 1;
        }
    }
    (rows > 0).then_some(out)
}

/// An end of a jumper bar as a row has it: the bar's number, the level and the clamp.
type EndCell = (String, u8, u8);

/// What a row gives a terminal beside its type and part; blank is as it was.
#[derive(Debug, Default)]
pub(super) struct Given {
    rating: Option<Fuse>,
    levels: BTreeMap<u8, LevelLabel>,
    numbering: Option<TerminalNumbering>,
    bars: Vec<EndCell>,
    pub(super) accessories: Vec<Acc>,
}

impl Given {
    /// What the cells of a row give, `cell` reading each.
    ///
    /// # Errors
    /// A cell that does not read, in words.
    pub(super) fn of<'a>(cell: impl Fn(Extra) -> Option<&'a str>) -> Result<Given, CmdError> {
        let clip = |t: &str| ecad_model::naming::text::clip(t, 32).to_string();
        let mut given = Given::default();
        if let Some(t) = cell(Extra::Rating) {
            given.rating = Some(read_fuse(t).map_err(|m| CmdError::refused(format!("rating \"{}\": {m}", clip(t))))?);
        }
        for t in cell(Extra::LevelLabels).into_iter().flat_map(str::lines).map(str::trim).filter(|t| !t.is_empty()) {
            let read = t.split_once('=').and_then(|(n, l)| Some((n.trim().parse::<u8>().ok().filter(|n| *n > 0)?, LevelLabel::new(l.trim()).ok()?)));
            let (n, l) = read.ok_or_else(|| CmdError::refused(format!("\"{}\" is no level label: write 1=24V", clip(t))))?;
            given.levels.insert(n, l);
        }
        if let Some(t) = cell(Extra::Numbering) {
            let read = TerminalNumbering::parse(t);
            given.numbering =
                Some(read.ok_or_else(|| CmdError::refused(format!("\"{}\" is no numbering: write pass_through or new_number", clip(t))))?);
        }
        for t in listed(cell(Extra::JumperBars)) {
            let read = ecad_model::connectivity::jumper_bars::split_level(t).ok().filter(|(n, _)| n.parse::<u32>().is_ok());
            let (n, at) =
                read.ok_or_else(|| CmdError::refused(format!("\"{}\" is no jumper bar: write its number, 1 or 1.2 on level 2", clip(t))))?;
            let (level, clamp) = at.unwrap_or((1, None));
            given.bars.push((n.to_string(), u8::try_from(level).unwrap_or(1), clamp.unwrap_or(1)));
        }
        for t in listed(cell(Extra::Accessories)) {
            given.accessories.push(Acc::parse(t).ok_or_else(|| CmdError::refused(format!("\"{}\" is not an accessory", clip(t))))?);
        }
        if given.accessories.len() > MAX_ITEMS {
            return Err(CmdError::refused(format!("a place holds at most {MAX_ITEMS} accessories")));
        }
        Ok(given)
    }

    /// Give block `b`, a `ty`, what is its own: its rating, level labels, numbering and marker.
    ///
    /// # Errors
    /// What its type cannot have, in words.
    pub(super) fn dress(&self, b: &mut TerminalBlock, ty: &BlockType) -> Result<(), CmdError> {
        if let Some(n) = self.levels.keys().chain(self.bars.iter().map(|(_, n, _)| n)).find(|n| u32::from(**n) > ty.count()) {
            return Err(CmdError::refused(format!("{} has no level {n}", b.label)));
        }
        if let Some(f) = &self.rating {
            let BlockFunction::Fuse(rating) = &mut b.function else {
                return Err(CmdError::refused(format!("a rating is for a fuse terminal, and {} is {}", b.label, ty.type_word())));
            };
            rating.clone_from(f);
        }
        b.levels.extend(self.levels.iter().map(|(n, l)| (*n, l.clone())));
        b.numbering = self.numbering.or(b.numbering);
        b.marker |= self.accessories.contains(&Acc::Marker);
        Ok(())
    }
}

/// The items of a cell, apart by commas.
fn listed(cell: Option<&str>) -> impl Iterator<Item = &str> {
    cell.into_iter().flat_map(|t| t.split(',')).map(str::trim).filter(|t| !t.is_empty())
}

/// Put on `strip` the accessories after each terminal of `given` that are not there yet, and those of `closing` that open
/// and close it. How many were put.
///
/// # Errors
/// A place with more than it holds.
pub(super) fn put_accessories(
    strip: &mut TerminalStrip, given: &BTreeMap<&str, &Given>, closing: &BTreeMap<&str, Given>, ids: &mut IdAllocator,
) -> Result<usize, CmdError> {
    let full = || CmdError::refused(format!("A place holds at most {MAX_ITEMS} accessories."));
    let there = items::after_blocks(strip);
    let mut put = 0;
    let mut to_add: Vec<StripItem> = Vec::new();
    let mut out = Vec::with_capacity(strip.items.len());
    for i in std::mem::take(&mut strip.items) {
        // What a terminal gets goes after what follows it already.
        if i.as_block().is_some() || i.closes() {
            out.append(&mut to_add);
        }
        if let StripItemKind::TerminalBlock(b) = &i.kind
            && let Some(g) = given.get(b.label.as_str())
        {
            let has = there.get(&i.id).map(Vec::as_slice).unwrap_or_default();
            let new = g.accessories.iter().filter(|a| !has.contains(a));
            to_add = new.filter_map(|a| if let Acc::Gap(g) = a { Some(StripItem::accessory(ids.fresh(), g.clone(), false)) } else { None }).collect();
            if has.len() + to_add.len() > MAX_ITEMS {
                return Err(full());
            }
            put += to_add.len();
        }
        out.push(i);
    }
    out.append(&mut to_add);
    strip.items = out;
    let order: Vec<String> = strip.blocks().map(|(_, b)| b.label.to_string()).collect();
    for (gap, spot) in [(START, Spot::Start), (END, Spot::End)] {
        let Some(g) = closing.get(gap) else { continue };
        let mut all = spot.items(strip, &order);
        let had = all.len();
        let new: Vec<Acc> = g.accessories.iter().filter(|a| matches!(a, Acc::Gap(_)) && !all.contains(a)).cloned().collect();
        // What closes a strip is outermost: at its start the first, at its end the last.
        if spot == Spot::Start {
            all.splice(0..0, new)
        } else {
            all.splice(had..had, new)
        };
        if all.len() > MAX_ITEMS {
            return Err(full());
        }
        put += all.len() - had;
        if all.len() > had {
            spot.put(strip, &order, &all, ids)?;
        }
    }
    Ok(put)
}

/// Join on `strip` the terminals of `given` that have a jumper bar number in common, but for those one bar joins already.
/// How many bars were made.
///
/// # Errors
/// The strip has no number left for a bar.
pub(super) fn put_jumper_bars(strip: &mut TerminalStrip, given: &BTreeMap<&str, &Given>) -> Result<usize, CmdError> {
    let mut bars: BTreeMap<&str, Vec<BarEnd>> = BTreeMap::new();
    for (item, b) in strip.blocks() {
        for (n, level, clamp) in given.get(b.label.as_str()).into_iter().flat_map(|g| &g.bars) {
            let ends = bars.entry(n.as_str()).or_default();
            let end = BarEnd { item, level: *level, clamp: *clamp };
            // A row's own ends are the last ones here.
            if !ends.iter().rev().take_while(|e| e.item == item).any(|e| *e == end) {
                ends.push(end);
            }
        }
    }
    let mut on: BTreeMap<BarEnd, BTreeSet<u32>> = BTreeMap::new();
    for (n, j) in &strip.jumper_bars {
        for e in &j.ends {
            on.entry(*e).or_default().insert(*n);
        }
    }
    let mut free = next_jumper_bar(strip);
    let mut made = 0;
    for ends in bars.into_values().filter(|e| e.len() > 1) {
        let mut each = ends.iter().map(|e| on.get(e));
        let first = each.next().flatten().cloned().unwrap_or_default();
        let on_all = each.fold(first, |all, here| all.into_iter().filter(|n| here.is_some_and(|h| h.contains(n))).collect());
        if on_all.is_empty() {
            let n = free.ok_or(CmdError::refused(JUMPER_BARS_FULL))?;
            free = (n < MAX_JUMPER_BAR).then_some(n + 1);
            strip.jumper_bars.insert(n, JumperBar::of(ends));
            made += 1;
        }
    }
    Ok(made)
}

/// The numbers and names of `pasted` that become others because the strip has one of them in `taken`: the numbers go on
/// together from its highest, their gaps kept, and a name it has takes the number after them.
pub(super) fn numbered_on(pasted: &[&str], taken: &BTreeSet<&str>) -> BTreeMap<String, String> {
    let number = |l: &&str| crate::terminal_strips::plain_number(l);
    let highest = taken.iter().filter_map(number).max().unwrap_or(0);
    let numbers: BTreeSet<u32> = pasted.iter().filter_map(number).collect();
    let mut out = BTreeMap::new();
    let mut last = highest.max(numbers.last().copied().unwrap_or(0));
    if let Some(first) = numbers.first().filter(|_| pasted.iter().any(|l| number(l).is_some() && taken.contains(l))) {
        let on = |n: u32| (highest + 1).saturating_add(n - first);
        out.extend(numbers.iter().map(|n| (n.to_string(), on(*n).to_string())));
        last = numbers.last().map_or(last, |n| on(*n));
    }
    for name in pasted.iter().filter(|l| number(l).is_none() && taken.contains(*l)) {
        if !out.contains_key(*name) {
            last = last.saturating_add(1);
            out.insert((*name).to_string(), last.to_string());
        }
    }
    out
}
