//! A device's repeated part lines: one part given to one place on two or more lines, the main part included. The
//! Checks row (`part-twice`) and its two fixes (`partline … repeats`) read the same groups, so a button never offers
//! what the command would refuse.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::loose_part::ItemUnit;
use ecad_model::objects::parts::{Half, PartLine, PartRef};
use ecad_model::{Device, DeviceId, Document};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::checks::{Fill, Sentence};
use crate::error::CmdError;
use crate::reports::bom::{MAX_QTY_MILLI, Qty};
use crate::symbols::Side;

/// What becomes of the lines that repeat a part.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Repeats {
    /// One line with the quantities added up.
    Merge,
    /// One line with its own quantity.
    Remove,
}

/// One part on several lines of a device. Line 0 is the main part, line `n` the `n`th accessory.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Repeat {
    /// The lines, the kept one first: the main part when it is one of them, else the first.
    pub lines: Vec<u8>,
    /// What the lines add up to; none when that is more than one line holds.
    pub sum: Option<Qty>,
    /// The kept line with its blanks filled from the others, or the first field they give differently.
    pub kept: Result<PartLine, Differ>,
}

impl Repeat {
    /// The Checks row's words, for part `pn` of `tag`.
    pub(crate) fn said(&self, tag: &str, pn: &str) -> Sentence {
        let n = self.lines.len();
        let s = match (&self.kept, self.sum) {
            (Err(x), _) => return x.said(tag, pn, n),
            (Ok(_), Some(q)) => Sentence::new("{tag} lists {pn} on {n} lines: keep one line with Qty {qty}").with("qty", q.to_string()),
            (Ok(_), None) => Sentence::new("{tag} lists {pn} on {n} lines, together more than one line holds"),
        };
        s.with("tag", Fill::own(tag.to_string())).with("pn", pn.to_string()).with("n", n)
    }
}

/// A field two lines of a part give differently, with each value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Differ {
    Supplier(Vec<String>),
    OrderCode(Vec<String>),
    Description(Vec<String>),
    Pack(Vec<String>),
}

impl Differ {
    /// The row that says so, for part `pn` on `n` lines of `tag`.
    pub(crate) fn said(&self, tag: &str, pn: &str, n: usize) -> Sentence {
        let (s, values) = match self {
            Differ::Supplier(v) => (Sentence::new("{tag} lists {pn} on {n} lines with different suppliers ({values})"), v),
            Differ::OrderCode(v) => (Sentence::new("{tag} lists {pn} on {n} lines with different supplier part numbers ({values})"), v),
            Differ::Description(v) => (Sentence::new("{tag} lists {pn} on {n} lines with different descriptions ({values})"), v),
            Differ::Pack(v) => (Sentence::new("{tag} lists {pn} on {n} lines with different pack sizes ({values})"), v),
        };
        s.with("tag", Fill::own(tag.to_string())).with("pn", pn.to_string()).with("n", n).with("values", values.join(", "))
    }
}

fn low(v: Option<&str>) -> String {
    v.unwrap_or("").trim().to_lowercase()
}

/// The one value `values` give, blanks left out and case ignored, or all of them when they differ.
fn agreed<'a>(values: impl Iterator<Item = Option<&'a str>>) -> Result<(), Vec<String>> {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for v in values.flatten().filter(|v| !v.trim().is_empty()) {
        seen.entry(low(Some(v))).or_insert_with(|| v.trim().to_string());
    }
    if seen.len() > 1 { Err(seen.into_values().collect()) } else { Ok(()) }
}

/// `lines` as one line: the first with its blanks filled from the others.
fn together(lines: &[&PartLine]) -> Result<PartLine, Differ> {
    agreed(lines.iter().map(|l| l.supplier())).map_err(Differ::Supplier)?;
    agreed(lines.iter().map(|l| l.order_code())).map_err(Differ::OrderCode)?;
    agreed(lines.iter().map(|l| l.description.as_ref().map(|t| t.as_str()))).map_err(Differ::Description)?;
    // A line with no pack counts pieces, so its quantity does not add to one that counts packs.
    let packs: BTreeSet<u32> = lines.iter().map(|l| l.pack.map_or(1, std::num::NonZeroU32::get)).collect();
    if packs.len() > 1 {
        return Err(Differ::Pack(packs.iter().map(u32::to_string).collect()));
    }
    let mut kept = lines.first().map(|l| (*l).clone()).unwrap_or_default();
    let mut bought = kept.bought_from.take().unwrap_or(PartRef { company: None, part_number: None });
    for l in lines {
        let other = l.bought_from.as_ref();
        bought.company = bought.company.or_else(|| other.and_then(|r| r.company.clone()));
        bought.part_number = bought.part_number.or_else(|| other.and_then(|r| r.part_number.clone()));
        kept.description = kept.description.or_else(|| l.description.clone());
        kept.consumable = kept.consumable.or(l.consumable);
    }
    kept.bought_from = (!bought.is_blank()).then_some(bought);
    Ok(kept)
}

/// The parts device `d` lists on more than one line. Lines are the same when they give one part to one place: another
/// connector half, kit or `for` is another use of it, and lengths are cut one by one. `halves` are the connector's
/// halves on the BOM (a line that names none is the first's; its main part is the whole connector's), `main` whether its
/// main part is a BOM entry of its own.
pub(crate) fn repeats(d: &Device, halves: &[Side], main: bool) -> Vec<Repeat> {
    if d.accessories.is_empty() {
        return Vec::new();
    }
    let half = |h: Option<Half>| {
        let named = h.map(|h| if h == Half::Plug { Side::Plug } else { Side::Socket });
        halves.iter().position(|s| Some(*s) == named).or(halves.first().map(|_| 0))
    };
    let mut groups: BTreeMap<_, Vec<(u8, &PartLine)>> = BTreeMap::new();
    let first = d.main.as_deref().filter(|_| main).map(|m| (0, m, None, None, BTreeSet::new()));
    let rest = d.accessories.iter().zip(1u8..).map(|(a, n)| {
        let named: BTreeSet<&str> = a.applies_to.iter().map(|s| s.as_str()).collect();
        (n, &a.line, half(a.half), a.kit.as_ref().map(|k| k.as_str()), named)
    });
    for (n, line, place, kit, named) in first.into_iter().chain(rest) {
        if line.part_number().is_none() || line.counted_in() == ItemUnit::Metres {
            continue;
        }
        groups.entry((low(line.maker()), low(line.part_number()), place, kit, named)).or_default().push((n, line));
    }
    let mut out: Vec<Repeat> = groups
        .into_values()
        .filter(|g| g.len() > 1)
        .map(|g| {
            let lines: Vec<&PartLine> = g.iter().map(|(_, l)| *l).collect();
            let sum = lines.iter().try_fold(0u64, |s, l| s.checked_add(l.count().0)).filter(|s| *s <= MAX_QTY_MILLI);
            Repeat { lines: g.iter().map(|(n, _)| *n).collect(), sum: sum.map(Qty), kept: together(&lines) }
        })
        .collect();
    out.sort_by_key(|r| r.lines.first().copied());
    out
}

/// Device `c` after `what` is done to the lines that repeat its part line `line` (0: the main part), with the kept
/// line's number and its quantity.
///
/// # Errors
/// No such device; no repeat at that line; lines that give a field differently; a sum more than one line holds.
pub(crate) fn planned(doc: &Document, c: DeviceId, line: u8, what: Repeats) -> Result<(Device, u8, PartLine), CmdError> {
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let tag = crate::devices::tags::tag_words(doc, c);
    let found = repeats_of(doc, c).into_iter().find(|r| r.lines.contains(&line));
    let r = found.ok_or_else(|| {
        CmdError::refused(match line {
            0 => format!("No part line of {tag} repeats its main part."),
            n => format!("{tag} has no line that repeats part line {n}."),
        })
    })?;
    let first = r.lines.first().copied().unwrap_or(line);
    let mut kept = r.kept.map_err(|x| {
        let pn = line_of(d, first).and_then(PartLine::part_number).unwrap_or_default();
        CmdError::refused(format!("{}. Make them agree first.", x.said(&tag, pn, r.lines.len()).english()))
    })?;
    if what == Repeats::Merge {
        let sum = r.sum.ok_or_else(|| CmdError::refused("Together they are more than 9999, the most one line holds."))?;
        kept.quantity = Some(ecad_model::objects::loose_part::Qty(sum.0));
    }
    let mut after = d.clone();
    match usize::from(first).checked_sub(1) {
        None => after.main = Some(Box::new(kept.clone())),
        Some(i) => {
            if let Some(a) = after.accessories.get_mut(i) {
                a.line = kept.clone();
            }
        }
    }
    let mut n = 0u8;
    after.accessories.retain(|_| {
        n = n.saturating_add(1);
        n == first || !r.lines.contains(&n)
    });
    Ok((after, first, kept))
}

fn line_of(d: &Device, n: u8) -> Option<&PartLine> {
    match usize::from(n).checked_sub(1) {
        None => d.main.as_deref(),
        Some(i) => d.accessories.get(i).map(|a| &a.line),
    }
}

/// [`repeats`] of device `c`, read from the document.
fn repeats_of(doc: &Document, c: DeviceId) -> Vec<Repeat> {
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let halves: Vec<Side> = crate::connectors::bom_halves(doc, c, &mut crate::locations::BoxCache::default()).iter().map(|h| h.side).collect();
    repeats(d, &halves, main_is_an_entry(doc, c, d))
}

/// Whether device `c`'s main part is one BOM entry: a strip's rows come from its terminals, and a part that names nothing
/// to buy has none.
fn main_is_an_entry(doc: &Document, c: DeviceId, d: &Device) -> bool {
    d.main.as_deref().is_some_and(PartLine::is_bought) && crate::terminal_strips::strip_of(doc, c).is_none()
}
