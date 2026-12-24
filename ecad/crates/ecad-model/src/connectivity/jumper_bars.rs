//! Jumper bars: terminal blocks of one terminal strip joined electrically by the strip's typed jumper bars
//! ([`crate::objects::devices::TerminalStrip::jumper_bars`]), never a wire.
//!
//! # Semantics
//! - A jumper bar has a number 1…[`MAX_JUMPER_BAR`] (its key in the strip's map) and the [`BarEnd`]s it joins: each an
//!   item of the strip by id, a level of it and a clamp of that level. It joins what it lists and nothing else. A
//!   connection point's level and clamp come from its key ([`level_of_key`]): `.n.c` (level n, clamp c); any other key is
//!   level 1.
//! - [`crate::connectivity`] joins the connection points of the strip on the ends a jumper bar lists: the points whose
//!   label is the item's (code, not format). An end no point is on joins nothing; it is never an error here (a Checks
//!   row). Two jumper bars that list one end join through it, whether or not a page draws that end: a strip's plan may
//!   link a level no page shows. A bar that lists a level of a position also joins the levels the block bridges to it
//!   inside, whether or not a page draws the listed level.
//! - **Text.** People write a jumper bar as text (`1-4`, `7, 9, 11`, `1.2-8.2`, `7.1/2`, `1.1-1.3`): an end whose text
//!   ends in `.` + digits (+ an optional `/` and a clamp) names a level of a position. [`parse`] reads that text into
//!   [`Positions`]; [`Positions::of_ends`] works it out from a bar's ends and the order on the rail; the text is never
//!   stored.
//! - In [`Positions`] a range whose two ends have the same position is a **level range** (a cross-level jumper bar, levels
//!   `from` to `to`); any other range is a **position range**: every label from `from` to `to` in natural order
//!   ([`natural_key`]), both on one level. `from` is never after `to`; a range is never written for one end.
//!
//! This module holds no I/O and does not depend on any CADCraft crate.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::Document;
use crate::error::{ParseError, Parsed};
use crate::geometry::point::PointKey;
use crate::naming::id::{ConnectionPointId, DeviceId, StripItemId};
use crate::objects::devices::{PositionLabel, TerminalStrip};

/// The highest jumper bar number.
pub const MAX_JUMPER_BAR: u32 = 999;
/// Most items one jumper bar's text names.
pub const MAX_ITEMS: usize = 999;
/// Most ends one jumper bar joins.
pub const MAX_ENDS: usize = 10_000;
/// Most characters of one position label.
pub const MAX_LABEL_CHARS: usize = 16;
/// Most characters of a jumper bar's text read.
pub const MAX_TEXT_CHARS: usize = 20_000;

/// The highest level number a jumper bar or a level key may name.
pub(crate) const MAX_LEVEL: u32 = 99;

/// A terminal's level and clamp from its key: `.2.1` → (2, 1). A side of a terminal's circle (`.edge.n`) is level 1,
/// on its clamp ([`crate::Compass::clamp_number`]); any key that does not start with `.` is level 1, clamp 1; a dotted key that
/// does not read (`.0`, `.-1`, `.x`) is `None`.
pub fn level_of_key(key: Option<&PointKey>) -> Option<(u32, u8)> {
    match key {
        None | Some(PointKey::Def(_)) => Some((1, 1)),
        Some(PointKey::Edge(c)) => Some((1, c.clamp_number())),
        Some(PointKey::Level { level, clamp }) => {
            let n = u32::from(*level);
            (1..=MAX_LEVEL).contains(&n).then_some((n, *clamp))
        }
        Some(_) => None,
    }
}

/// `2`, `1/2` → (level, the clamp it names); `None` when it does not read or is out of range.
fn level_text(k: &str) -> Option<(u32, Option<u8>)> {
    let (digits, clamp) = match k.split_once('/') {
        Some((d, c)) if !c.is_empty() && c.len() <= 2 && crate::naming::words::is_digits(c) => (d, Some(c.parse::<u8>().ok().filter(|c| *c >= 1)?)),
        Some(_) => return None,
        None => (k, None),
    };
    if digits.len() > 2 || !crate::naming::words::is_digits(digits) {
        return None;
    }
    let n: u32 = digits.parse().ok()?;
    (1..=MAX_LEVEL).contains(&n).then_some((n, clamp))
}

/// An endpoint whose tail looks like a level but is none (`1.0`, `1.999`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadLevel;

/// An endpoint's text split into its position and level: the last `.digits` (+ `/` and a clamp)
/// is the level. `Err` when that tail looks like a level but is not one (`1.0`, `1.999`).
pub fn split_level(end: &str) -> Result<(&str, Option<(u32, Option<u8>)>), BadLevel> {
    let Some((pos, tail)) = end.rsplit_once('.') else { return Ok((end, None)) };
    let core = tail.split_once('/').map_or(tail, |(d, _)| d);
    if pos.is_empty() || !crate::naming::words::is_digits(core) {
        return Ok((end, None));
    }
    level_text(tail).map(|l| (pos, Some(l))).ok_or(BadLevel)
}

/// The natural sort key of a label: digit runs compare as numbers (`2` before `10`).
pub fn natural_key(s: &str) -> Vec<(u8, u128, String)> {
    let mut out = Vec::new();
    let mut digits = String::new();
    let mut other = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            if !other.is_empty() {
                out.push((1, 0, std::mem::take(&mut other)));
            }
            digits.push(ch);
        } else {
            if !digits.is_empty() {
                out.push((0, digits.parse().unwrap_or(u128::MAX), std::mem::take(&mut digits)));
            }
            other.push(ch);
        }
    }
    if !digits.is_empty() {
        out.push((0, digits.parse().unwrap_or(u128::MAX), digits));
    }
    if !other.is_empty() {
        out.push((1, 0, other));
    }
    out
}

fn cmp_labels(a: &str, b: &str) -> Ordering {
    natural_key(a).cmp(&natural_key(b))
}

/// One end of a jumper bar item: a position, a level of it and a clamp of that level.
///
/// # Example
/// ```
/// use ecad_model::connectivity::jumper_bars::End;
/// let e = End::of("7", 1, 2);
/// assert_eq!(e.text(), "7.1/2");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct End {
    pub position: PositionLabel,
    /// The level, 1…99 (absent: level 1).
    pub level: Option<u8>,
    /// The clamp of that level, 1…99 (absent: clamp 1).
    pub clamp: Option<u8>,
}

impl End {
    /// Position `position`, level `level`, clamp `clamp`, each 1 left out. A label that is not a valid position label
    /// keeps its first [`MAX_LABEL_CHARS`] characters.
    pub fn of(position: &str, level: u32, clamp: u8) -> End {
        let position = PositionLabel::new(position).unwrap_or_else(|_| {
            let cut: String = position.chars().take(MAX_LABEL_CHARS).collect();
            PositionLabel::new(&cut).unwrap_or_else(|_| crate::text!(PositionLabel, "?"))
        });
        End { position, level: u8::try_from(level).ok().filter(|l| *l != 1), clamp: (clamp != 1).then_some(clamp) }
    }

    /// Its level: 1 when none is given.
    pub fn level(&self) -> u32 {
        self.level.map_or(1, u32::from)
    }

    /// Its clamp: 1 when none is given.
    pub fn clamp(&self) -> u8 {
        self.clamp.unwrap_or(1)
    }

    /// As people write it: `p` for level 1, clamp 1 of an undotted position, else `p.n`, with `/c` for a clamp other
    /// than clamp 1 (`3.1/2`).
    pub fn text(&self) -> String {
        let p = self.position.as_str();
        match self.clamp() {
            1 if self.level() == 1 && !p.contains('.') => p.to_string(),
            1 => format!("{p}.{}", self.level()),
            c => format!("{p}.{}/{c}", self.level()),
        }
    }
}

/// One item of a jumper bar's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    One(End),
    /// From `from` to `to`, both included, `from` not after `to`.
    Range {
        from: End,
        to: End,
    },
}

/// A jumper bar's positions as people write them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Positions(pub Vec<Item>);

/// One end a jumper bar joins: a terminal block of its strip, a level of it and a clamp of that level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarEnd {
    /// The terminal block's item on the strip.
    pub item: StripItemId,
    /// The level, 1…99 (left out: level 1).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub level: u8,
    /// The clamp of that level, 1…99 (left out: clamp 1).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub clamp: u8,
}

fn one() -> u8 {
    1
}

fn is_one(n: &u8) -> bool {
    *n == 1
}

/// A strip's jumper bar: the ends it joins, when it has one of its own its part (each blank field takes the
/// strip's jumper part's, then the project's: [`crate::objects::parts::PartLine::over`]), and whether it is drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumperBar {
    /// What it joins, each end once.
    pub ends: Vec<BarEnd>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<crate::objects::parts::PartLine>,
    /// Whether its pieces are drawn at its terminals. A hidden jumper bar still joins its ends' nets and is still
    /// bought; only its drawing is left off. Written only when false.
    #[serde(default = "shown_default", skip_serializing_if = "is_shown")]
    pub shown: bool,
}

fn shown_default() -> bool {
    true
}

fn is_shown(shown: &bool) -> bool {
    *shown
}

impl Default for JumperBar {
    fn default() -> JumperBar {
        JumperBar::of(Vec::new())
    }
}

impl JumperBar {
    /// A drawn jumper bar joining `ends`, with no part of its own.
    pub fn of(ends: Vec<BarEnd>) -> JumperBar {
        JumperBar { ends, part: None, shown: true }
    }

    /// Why its ends are not well formed, if they are not: none or more than [`MAX_ENDS`], a level or clamp out of range,
    /// or one end twice.
    pub(crate) fn problem(&self) -> Option<String> {
        if self.ends.is_empty() {
            return Some("joins nothing".into());
        }
        if self.ends.len() > MAX_ENDS {
            return Some(format!("joins more than {MAX_ENDS} ends"));
        }
        let mut seen = std::collections::HashSet::new();
        self.ends.iter().find_map(|e| {
            if e.level == 0 || u32::from(e.level) > MAX_LEVEL {
                return Some(format!("names level {} of {}; levels are 1 to {MAX_LEVEL}", e.level, e.item));
            }
            if e.clamp == 0 || u32::from(e.clamp) > MAX_LEVEL {
                return Some(format!("names clamp {} of {}; clamps are 1 to {MAX_LEVEL}", e.clamp, e.item));
            }
            (!seen.insert(*e)).then(|| format!("joins level {}, clamp {} of {} twice", e.level, e.clamp, e.item))
        })
    }
}

fn refusal(text: &str) -> ParseError {
    let shown: String = text.chars().take(24).collect();
    let more = if text.chars().count() > 24 { "\u{2026}" } else { "" };
    jumper_bar(format!("\"{shown}{more}\" is not a jumper bar. Write positions like 1-4 or 7, 9, 11."))
}

fn jumper_bar(why: impl Into<std::borrow::Cow<'static, str>>) -> ParseError {
    ParseError::invalid(Parsed::JumperBar, why)
}

fn label(s: &str, text: &str) -> Result<String, ParseError> {
    let l = s.trim();
    if l.is_empty() || l.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(refusal(text));
    }
    if l.chars().count() > MAX_LABEL_CHARS {
        return Err(jumper_bar(format!("A position label has at most {MAX_LABEL_CHARS} characters.")));
    }
    Ok(l.to_string())
}

fn level_refusal(end: &str) -> ParseError {
    jumper_bar(format!("\"{end}\" names no level. Levels are 1 to {MAX_LEVEL}: write 4.2 for position 4, level 2."))
}

/// An end's text read: its position and level split off ([`split_level`]).
fn end_of(l: &str) -> Result<End, ParseError> {
    let (pos, lv) = split_level(l).map_err(|_| level_refusal(l))?;
    let (level, clamp) = lv.unwrap_or((1, None));
    let position = PositionLabel::new(pos).map_err(|_| jumper_bar(format!("\"{pos}\" is not a position label.")))?;
    Ok(End { position, level: u8::try_from(level).ok().filter(|n| *n != 1), clamp: clamp.filter(|c| *c != 1) })
}

/// Read a jumper bar's text (spaces ignored).
///
/// # Errors
/// Unreadable text, an empty item, a label longer than [`MAX_LABEL_CHARS`], more than
/// [`MAX_ITEMS`] items, in words with the way forward.
pub fn parse(text: &str) -> Result<Positions, ParseError> {
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(jumper_bar(format!("A jumper bar names at most {MAX_ITEMS} positions.")));
    }
    let mut items = Vec::new();
    for part in text.split(',') {
        if items.len() >= MAX_ITEMS {
            return Err(jumper_bar(format!("A jumper bar names at most {MAX_ITEMS} positions.")));
        }
        let part = part.trim();
        match part.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (label(a, text)?, label(b, text)?);
                if b.contains('-') {
                    return Err(refusal(text));
                }
                let (ea, eb) = (end_of(&a)?, end_of(&b)?);
                if ea.position != eb.position && ea.level() != eb.level() {
                    let (pa, pb, la, lb) = (&ea.position, &eb.position, ea.level(), eb.level());
                    return Err(jumper_bar(format!(
                        "\"{a}-{b}\" joins different levels at different positions. Write it as a run on one level and a run of levels, such as {pa}.{la}-{pb}.{la}, {pb}.{la}-{pb}.{lb}; a level no page draws may be named."
                    )));
                }
                items.push(match order_of(&ea, &eb) {
                    Ordering::Less => Item::Range { from: ea, to: eb },
                    Ordering::Equal => Item::One(ea),
                    Ordering::Greater => Item::Range { from: eb, to: ea },
                });
            }
            None => items.push(Item::One(end_of(&label(part, text)?)?)),
        }
    }
    Ok(Positions(items))
}

/// The order of two range ends: by level (then clamp) for one position, by position label otherwise.
fn order_of(a: &End, b: &End) -> Ordering {
    if a.position == b.position { (a.level(), a.clamp()).cmp(&(b.level(), b.clamp())) } else { cmp_labels(a.position.as_str(), b.position.as_str()) }
}

/// One item of a jumper bar, read for matching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    /// Positions `a` to `b` (natural order; equal for one position) on one level and point.
    Positions { a: String, b: String, level: u32, point: Option<u8> },
    /// Levels `lo` to `hi` of one position: a cross-level jumper bar.
    Levels { position: String, lo: u32, hi: u32 },
}

impl Item {
    /// The item read for matching.
    pub fn span(&self) -> Span {
        let (a, b) = match self {
            Item::One(x) => (x, x),
            Item::Range { from, to } => (from, to),
        };
        if a.position == b.position && a.level() != b.level() {
            return Span::Levels { position: a.position.to_string(), lo: a.level().min(b.level()), hi: a.level().max(b.level()) };
        }
        Span::Positions { a: a.position.to_string(), b: b.position.to_string(), level: a.level(), point: a.clamp.or(b.clamp) }
    }

    /// Its ends: one, or a range's two.
    pub fn ends(&self) -> Vec<&End> {
        match self {
            Item::One(x) => vec![x],
            Item::Range { from, to } => vec![from, to],
        }
    }

    /// As people write it: `1-4`, `7`; a level range names both levels (`3.1-3.3`).
    pub fn text(&self) -> String {
        match self {
            Item::One(x) => x.text(),
            Item::Range { from, to } if from.position == to.position => {
                let end = |e: &End| match e.clamp() {
                    1 => format!("{}.{}", e.position, e.level()),
                    c => format!("{}.{}/{c}", e.position, e.level()),
                };
                format!("{}-{}", end(from), end(to))
            }
            Item::Range { from, to } => format!("{}-{}", from.text(), to.text()),
        }
    }
}

impl Positions {
    /// `ends` of `strip` as people write them: ends on one level and clamp in rail order, others as listed; ends on
    /// neighbouring terminal blocks are a run (`1-4`), ends on neighbouring levels of one block a run of levels
    /// (`1.1-1.3`), which also starts at the last block of a run before it (`1-4, 4.1-4.3`). An end whose item the strip
    /// does not have is left out.
    pub fn of_ends(strip: &TerminalStrip, ends: &[BarEnd]) -> Positions {
        if ends.is_empty() {
            return Positions::default();
        }
        let at: std::collections::HashMap<StripItemId, (usize, &PositionLabel)> =
            strip.blocks().enumerate().map(|(i, (id, b))| (id, (i, &b.label))).collect();
        let mut v: Vec<(usize, &PositionLabel, u8, u8)> =
            ends.iter().filter_map(|e| at.get(&e.item).map(|(i, l)| (*i, *l, e.level, e.clamp))).collect();
        if v.windows(2).all(|w| matches!(w, [a, b] if (a.2, a.3) == (b.2, b.3))) {
            v.sort_by_key(|e| e.0);
        }
        type At<'a> = (usize, &'a PositionLabel, u8, u8);
        // How far a run from `i` goes, by whether each end follows the one before it.
        let run = |i: usize, follows: fn(&At<'_>, &At<'_>) -> bool| {
            let mut j = i;
            while let (Some(a), Some(b)) = (v.get(j), v.get(j + 1)) {
                if !follows(a, b) {
                    break;
                }
                j += 1;
            }
            j
        };
        let along = |i: usize| run(i, |a, b| b.0 == a.0 + 1 && (a.2, a.3) == (b.2, b.3));
        let up = |i: usize| run(i, |a, b| b.0 == a.0 && u16::from(b.2) == u16::from(a.2) + 1 && a.3 == 1 && b.3 == 1);
        let end = |i: usize| {
            v.get(i).map(|(_, l, level, clamp)| End {
                position: (*l).clone(),
                level: (*level != 1).then_some(*level),
                clamp: (*clamp != 1).then_some(*clamp),
            })
        };
        let mut out = Vec::new();
        let mut i = 0;
        while i < v.len() {
            let (a, b) = (along(i), up(i));
            let last = a.max(b);
            match (end(i), end(last)) {
                (Some(from), Some(to)) if last > i => out.push(Item::Range { from, to }),
                (Some(x), _) => out.push(Item::One(x)),
                (None, _) => {}
            }
            // The levels above a run's last block, unless the next end starts a run of its own.
            let levels = up(last);
            i = last + 1;
            if a > b && levels > last && !(levels == last + 1 && along(levels) > levels) {
                if let (Some(from), Some(to)) = (end(last), end(levels)) {
                    out.push(Item::Range { from, to });
                }
                i = levels + 1;
            }
        }
        Positions(out)
    }

    /// Whether the jumper bar names the position labelled `l` (on any level).
    pub fn contains(&self, l: &str) -> bool {
        Matcher::of(self).matches_keyed(l, &natural_key(l))
    }

    /// As people write it: `1-4, 7, 9, 11`.
    pub fn text(&self) -> String {
        self.0.iter().map(Item::text).collect::<Vec<_>>().join(", ")
    }

    /// The items read for matching.
    pub fn spans(&self) -> Vec<Span> {
        self.0.iter().map(Item::span).collect()
    }

    /// The one level every item names, when the jumper bar is on one level and crosses none (`1-4`: 1;
    /// `1.2-8.2`: 2; `1.1-1.3`: `None`).
    pub fn level(&self) -> Option<u32> {
        let mut out = None;
        for sp in self.spans() {
            match sp {
                Span::Positions { level, .. } if out.is_none_or(|l| l == level) => out = Some(level),
                _ => return None,
            }
        }
        out
    }

    /// The one clamp every item names (`Some(None)`: none written, clamp 1; `Some(Some(2))`: every item on
    /// clamp 2), or `None` when items differ or a cross-level item is present.
    pub fn point(&self) -> Option<Option<u8>> {
        let mut out: Option<Option<u8>> = None;
        for sp in self.spans() {
            match sp {
                Span::Positions { point, .. } if out.is_none_or(|p| p == point) => out = Some(point),
                _ => return None,
            }
        }
        out
    }

    /// Whether the jumper bar joins levels of one position (`1.1-1.3`).
    pub fn crosses_levels(&self) -> bool {
        self.spans().iter().any(|s| matches!(s, Span::Levels { .. }))
    }

    /// Every label the jumper bar names out of `order` (labels in plan order), in that order.
    pub fn select<'a>(&self, order: &'a [String]) -> Vec<&'a String> {
        let keys: Vec<Vec<(u8, u128, String)>> = order.iter().map(|l| natural_key(l)).collect();
        self.select_keyed(order, &keys)
    }

    /// [`Positions::select`] with the natural keys of `order` given (`keys[i]` is `order[i]`'s).
    pub fn select_keyed<'a>(&self, order: &'a [String], keys: &[Vec<(u8, u128, String)>]) -> Vec<&'a String> {
        let m = Matcher::of(self);
        order.iter().zip(keys).filter(|(l, k)| m.matches_keyed(l, k)).map(|(l, _)| l).collect()
    }

    /// The positions the items name that are not in `order` (a single position missing, or a
    /// range end missing).
    pub fn missing(&self, order: &[String]) -> Vec<String> {
        let has = |l: &str| order.iter().any(|o| o == l);
        let mut out: Vec<String> = Vec::new();
        for sp in self.spans() {
            let ends = match &sp {
                Span::Positions { a, b, .. } => vec![a.clone(), b.clone()],
                Span::Levels { position, .. } => vec![position.clone()],
            };
            for e in ends {
                if !has(&e) && !out.contains(&e) {
                    out.push(e);
                }
            }
        }
        out
    }
}

/// The positions `labels` (plan order) as canonical text: runs of consecutive positions in
/// `order` become ranges (`1, 2, 3, 4` → `1-4`); a run of two stays a range.
pub fn canonical(labels: &[&String], order: &[String]) -> String {
    let idx = |l: &String| order.iter().position(|o| o == l);
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<(usize, &String)> = Vec::new();
    let flush = |run: &mut Vec<(usize, &String)>, out: &mut Vec<String>| {
        match (run.first(), run.last()) {
            (Some((_, a)), Some((_, b))) if run.len() >= 2 => out.push(format!("{a}-{b}")),
            (Some((_, a)), _) => out.push((*a).clone()),
            _ => {}
        }
        run.clear();
    };
    for l in labels {
        match idx(l) {
            Some(i) => {
                if run.last().is_some_and(|(j, _)| j + 1 != i) {
                    flush(&mut run, &mut out);
                }
                run.push((i, l));
            }
            None => {
                flush(&mut run, &mut out);
                out.push((*l).clone());
            }
        }
    }
    flush(&mut run, &mut out);
    out.join(", ")
}

/// The device `d`'s strip, when it is a terminal strip.
fn strip_of(d: &crate::Device) -> Option<&TerminalStrip> {
    match &d.device_type {
        crate::objects::devices::DeviceType::TerminalStrip(s) => Some(s),
        _ => None,
    }
}

/// The jumper bars of the device `d` when it is a terminal strip, by number (none for any other device).
pub fn of(d: &crate::Device) -> impl Iterator<Item = (u32, &JumperBar)> {
    strip_of(d).into_iter().flat_map(|s| s.jumper_bars.iter().map(|(n, j)| (*n, j)))
}

/// Positions as typed, ready for many lookups by label: single positions hashed, range ends keyed once (a lookup costs
/// the ranges, never the whole list).
struct Matcher {
    ones: std::collections::HashSet<String>,
    ranges: Vec<(NaturalKey, NaturalKey)>,
}

/// A label's natural sort key ([`natural_key`]).
pub(crate) type NaturalKey = Vec<(u8, u128, String)>;

impl Matcher {
    fn of(p: &Positions) -> Matcher {
        let mut m = Matcher { ones: Default::default(), ranges: Vec::new() };
        for sp in p.spans() {
            match sp {
                Span::Positions { a, b, .. } if a != b => m.ranges.push((natural_key(&a), natural_key(&b))),
                Span::Positions { a: position, .. } | Span::Levels { position, .. } => {
                    m.ones.insert(position);
                }
            }
        }
        m
    }

    /// Whether they name the position labelled `l` (key `k`), on any level.
    fn matches_keyed(&self, l: &str, k: &NaturalKey) -> bool {
        self.ones.contains(l) || self.ranges.iter().any(|(a, b)| a <= k && k <= b)
    }
}

/// The ends some jumper bars of one strip join, by position label: each a level and a clamp of it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Joins(std::collections::BTreeMap<String, std::collections::BTreeSet<(u8, u8)>>);

impl Joins {
    /// Whether they join the end at position `l`, level `level`, clamp `clamp`.
    fn has(&self, l: &str, level: u32, clamp: u8) -> bool {
        self.0.get(l).is_some_and(|v| u8::try_from(level).is_ok_and(|n| v.contains(&(n, clamp))))
    }

    /// Whether they join connection point `t` (id `id`): it is on one of their ends, or the block joins it inside (a
    /// bridge of a definition showing it) to a level that is, drawn on a page or not: a level of a placed position is
    /// part of the block, so a bar ending on one no page draws still reaches the position's net.
    fn join(&self, doc: &Document, id: ConnectionPointId, t: &crate::ConnectionPoint) -> bool {
        let Some(l) = t.label.as_deref().filter(|l| self.0.contains_key(*l)) else { return false };
        if level_of_key(t.key.as_ref()).is_some_and(|(n, c)| self.has(l, n, c)) {
            return true;
        }
        let Some(key) = t.key.as_ref().filter(|k| k.as_def().is_none()) else { return false };
        doc.representations_showing(id)
            .filter_map(|(_, r)| doc.rep_definition(r))
            .flat_map(|d| d.bridged_with(key))
            .filter_map(|k| level_of_key(Some(k)))
            .any(|(n, c)| self.has(l, n, c))
    }

    fn add(&mut self, other: &Joins) {
        for (l, v) in &other.0 {
            self.0.entry(l.clone()).or_default().extend(v);
        }
    }

    fn meets(&self, other: &Joins) -> bool {
        self.0.iter().any(|(l, v)| other.0.get(l).is_some_and(|w| !v.is_disjoint(w)))
    }
}

/// What each jumper bar of device `d` joins, by number.
fn joins(d: &crate::Device) -> std::collections::BTreeMap<u32, Joins> {
    let Some(s) = strip_of(d).filter(|s| !s.jumper_bars.is_empty()) else { return Default::default() };
    let at: std::collections::HashMap<StripItemId, &PositionLabel> = s.blocks().map(|(id, b)| (id, &b.label)).collect();
    let of_bar = |j: &JumperBar| {
        let mut out = Joins::default();
        for e in &j.ends {
            if let Some(l) = at.get(&e.item) {
                out.0.entry(l.to_string()).or_default().insert((e.level, e.clamp));
            }
        }
        out
    };
    s.jumper_bars.iter().map(|(n, j)| (*n, of_bar(j))).collect()
}

/// Labels in plan order: natural order ([`natural_key`]), each once. The one ordering of a strip's
/// positions, used by ECAD's strips, accessories and jumper bars.
pub fn plan_order(labels: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut v: Vec<(NaturalKey, String)> = labels.into_iter().map(|l| (natural_key(&l), l)).collect();
    v.sort();
    v.dedup_by(|a, b| a.1 == b.1);
    v.into_iter().map(|(_, l)| l).collect()
}

/// Jumper bars of one strip as they join: two bars on one end join through it whether or not a page draws that end (a
/// strip's plan may link levels no page shows), so each entry is what the bars joined that way join together.
fn grouped(bars: impl IntoIterator<Item = Joins>) -> Vec<Joins> {
    let mut out: Vec<Joins> = Vec::new();
    for mut bar in bars {
        out.retain(|g| {
            let meets = g.meets(&bar);
            if meets {
                bar.add(g);
            }
            !meets
        });
        out.push(bar);
    }
    out
}

/// The terminals of strip `c` (its record `d`) that its jumper bars join, one list per group of bars that meet: each
/// list is one conductor.
pub fn joined(doc: &Document, c: DeviceId, d: &crate::Device) -> Vec<Vec<ConnectionPointId>> {
    let groups = grouped(joins(d).into_values());
    groups.iter().map(|g| doc.connection_points_of(c).filter(|(t, x)| g.join(doc, *t, x)).map(|(t, _)| t).collect()).collect()
}

/// The terminals of `component` joined to `t` by its jumper bars (not `t` itself), level by level, also through a
/// level no page draws. One pass over the component's terminals per group of jumper bars that joins `t`.
pub fn linked(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let Some(term) = doc.connection_points.get(&t) else { return Vec::new() };
    let Some(comp) = term.device().and_then(|d| doc.devices.get(&d)) else { return Vec::new() };
    // Most terminal blocks are on no bar: told without working out what every bar joins.
    let Some(strip) = strip_of(comp).filter(|s| !s.jumper_bars.is_empty()) else { return Vec::new() };
    let item = strip.blocks().find(|(_, b)| Some(b.label.as_str()) == term.label.as_deref()).map(|(id, _)| id);
    if !strip.jumper_bars.values().flat_map(|j| &j.ends).any(|e| Some(e.item) == item) {
        return Vec::new();
    }
    let mut out = std::collections::BTreeSet::new();
    for g in grouped(joins(comp).into_values()).iter().filter(|g| g.join(doc, t, term)) {
        out.extend(doc.connection_points_of(term.owner).filter(|(id, x)| *id != t && g.join(doc, *id, x)).map(|(id, _)| id));
    }
    out.into_iter().collect()
}

/// The terminals of `component` that `bars` join, with those of the bars `component` has on `doc` that meet them.
pub(crate) fn connection_points_named(doc: &Document, component: DeviceId, bars: Vec<Joins>) -> Vec<ConnectionPointId> {
    if bars.is_empty() {
        return Vec::new();
    }
    let has = doc.devices.get(&component).map(joins).unwrap_or_default();
    let reach: Vec<Joins> = grouped(has.into_values().chain(bars.iter().cloned())).into_iter().filter(|g| bars.iter().any(|b| g.meets(b))).collect();
    doc.connection_points_of(component).filter(|(id, x)| reach.iter().any(|g| g.join(doc, *id, x))).map(|(id, _)| id).collect()
}

/// What the jumper bars of device `a` join that the bar of that number of device `b` does not join the same: what a
/// `ModifyDevice` from `a` to `b` cuts (and, swapped, joins). A part change alone joins and cuts nothing.
pub(crate) fn changed(a: &crate::Device, b: &crate::Device) -> Vec<Joins> {
    let theirs = joins(b);
    joins(a).into_iter().filter(|(n, j)| theirs.get(n) != Some(j)).map(|(_, j)| j).collect()
}

/// Whether a `ModifyDevice` from `a` to `b` joins or cuts by jumper bar: some bar joins other ends.
pub fn positions_differ(a: &crate::Device, b: &crate::Device) -> bool {
    joins(a) != joins(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_reads_and_writes() {
        let p = parse(" 1 - 4 ,7").unwrap_or_default();
        assert_eq!(p.text(), "1-4, 7");
        assert!(p.contains("3") && p.contains("7") && !p.contains("5") && !p.contains("10"));
        assert_eq!(parse("4-1").map(|p| p.text()), Ok("1-4".into()));
        assert_eq!(parse("7.1/2, 1.2-8.2, 3.1-3.3").map(|p| p.text()), Ok("7.1/2, 1.2-8.2, 3.1-3.3".into()));
        assert!(parse("1-x-2").is_err());
        assert!(parse("1,,2").is_err());
        assert!(parse(&"1,".repeat(5_000)).is_err());
        assert!(parse(&"9".repeat(20)).is_err());
        let order: Vec<String> = (1..=12).map(|n| n.to_string()).collect();
        let pick: Vec<&String> = ["1", "2", "3", "4", "7", "9", "10"].iter().filter_map(|l| order.iter().find(|o| o == l)).collect();
        assert_eq!(canonical(&pick, &order), "1-4, 7, 9-10");
        assert_eq!(parse("3-15").map(|p| p.missing(&order)), Ok(vec!["15".to_string()]));
    }

    /// A strip of blocks 1 to 5, block n's item with id n.
    fn strip() -> TerminalStrip {
        use crate::objects::devices::{StripItem, TerminalBlock, TerminalTypeRef};
        let t = TerminalTypeRef(crate::naming::prefix::SymbolId { library: crate::LibraryId(1), definition: crate::DefinitionId(1) });
        let items =
            (1..=5u128).filter_map(|n| Some(StripItem::block(StripItemId(n), TerminalBlock::new(PositionLabel::new(&n.to_string()).ok()?, t))));
        TerminalStrip { items: items.collect(), ..TerminalStrip::default() }
    }

    #[test]
    fn a_bars_text_is_worked_out_from_its_ends_and_the_rail() {
        let end = |item: u128, level: u8, clamp: u8| BarEnd { item: StripItemId(item), level, clamp };
        for (ends, text) in [
            (vec![end(3, 1, 1), end(1, 1, 1), end(2, 1, 1), end(5, 1, 1)], "1-3, 5"),
            (vec![end(1, 2, 1), end(2, 2, 1)], "1.2-2.2"),
            (vec![end(1, 1, 1), end(1, 2, 1), end(1, 3, 1)], "1.1-1.3"),
            (vec![end(1, 2, 1), end(1, 5, 1)], "1.2, 1.5"),
            (vec![end(1, 1, 1), end(2, 1, 1), end(2, 2, 1), end(2, 3, 1)], "1-2, 2.1-2.3"),
            (vec![end(1, 1, 1), end(2, 1, 1), end(2, 2, 1), end(3, 2, 1)], "1-2, 2.2-3.2"),
            (vec![end(4, 1, 2), end(9, 1, 1)], "4.1/2"),
        ] {
            assert_eq!(Positions::of_ends(&strip(), &ends).text(), text);
        }
    }

    #[test]
    fn a_bar_with_no_end_or_one_twice_is_refused() {
        let end = BarEnd { item: StripItemId(1), level: 1, clamp: 1 };
        assert_eq!(JumperBar::of(vec![end]).problem(), None);
        for ends in [vec![], vec![end, end], vec![BarEnd { level: 0, ..end }], vec![BarEnd { clamp: 0, ..end }]] {
            assert!(JumperBar::of(ends).problem().is_some());
        }
    }
}
