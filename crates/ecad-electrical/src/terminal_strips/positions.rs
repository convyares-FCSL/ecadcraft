//! The positions of a terminal strip as drawn: the type and shown label of a terminal, the positions and spares of a strip, the
//! position a new terminal takes, and the marks of the levels on a page. What a terminal type is stands in [`super::terminal_blocks`].
//!
//! # Semantics
//! - A position's **type** is read from the starter of the symbols that draw it; the first drawn
//!   level (lowest terminal ID) decides when they differ (`position-mixed`).
//! - The **shown label** of level n of position p is the strip's own level label
//!   (`TerminalBlock::levels`), else `p` for a one-level type, else `p` + separator + level name (`1.L`).
//!   Separator and level names are registry entries (`crate::defaults::terminal_blocks`), resolved strip → project →
//!   built-in.

use super::terminal_blocks::{
    BlockType, CLAMPS, MAX_POSITION_CHARS, derived_label, feedthrough, jumper_bar_end, level_name, level_names, level_of, of_starter, p, pe_mark,
    rating_key, short, ticks,
};
use crate::CmdError;
use crate::symbols::StarterKey;
use ecad_model::connectivity::jumper_bars::natural_key;
use ecad_model::{ConnectionPointId, DeviceId, Document, Primitive, Pt, RepresentationId, Subject};
use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------- terminals and positions

/// The type a terminal is drawn as: the starter of the first symbol that shows it, else (an old
/// strip's first symbol, matched by key) the strip's own definition.
pub(crate) fn type_of_connection_point(doc: &Document, t: ConnectionPointId) -> &'static BlockType {
    let from_reps = doc.representations_showing(t).find_map(|(_, r)| crate::devices::tags::rep_starter(doc, r));
    let starter = from_reps.or_else(|| {
        let c = doc.connection_points().get(&t)?.device()?;
        let d = doc.devices().get(&c)?.definition?;
        crate::symbols::catalogue::of_definition(doc.definitions().get(&d)?)
    });
    starter.and_then(|s| of_starter(s.key)).map_or_else(feedthrough, |(t, _)| t)
}

/// The shown label of a strip terminal; `None` for a terminal with no label.
pub fn shown_label(doc: &Document, t: ConnectionPointId) -> Option<String> {
    let term = doc.connection_points().get(&t)?;
    let p = term.label.as_ref()?.to_string();
    let (n, _) = level_of(doc, t);
    let c = term.device()?;
    let strip = crate::terminal_strips::strip_of(doc, c);
    if let Some(v) = strip.and_then(|s| s.level_label(&p, n)) {
        return Some(v.to_string());
    }
    if !term.key.as_ref().is_some_and(|k| k.as_def().is_none()) {
        return Some(p);
    }
    // Only a strip's `.`-keys are levels; a connector pin (`.s`, `.p`) is named
    // by its half (`-X10.S:3`).
    if strip.is_none() {
        return Some(crate::connectors::pin_name(doc, t).unwrap_or(p));
    }
    Some(derived_label(doc, c, type_of_connection_point(doc, t), &p, n))
}

/// What strip `c`'s list of items drops with the terminals `dropped`, as notes: a level's own label when that level of its
/// position has no terminal left, and a position's fuse rating when it has none. The list itself follows the drawing
/// ([`super::items::follow`]).
pub(crate) fn dropped_notes(doc: &Document, c: DeviceId, dropped: &[ConnectionPointId]) -> Vec<String> {
    let mut notes = Vec::new();
    let Some(s) = crate::terminal_strips::strip_of(doc, c) else { return notes };
    let tag = crate::devices::tags::tag_words(doc, c);
    let left: BTreeSet<(String, u32)> = doc
        .connection_points_of(c)
        .filter(|(t, _)| !dropped.contains(t))
        .filter_map(|(t, x)| Some((x.label.as_ref()?.to_string(), level_of(doc, t).0)))
        .collect();
    let gone: BTreeSet<(String, u32)> = dropped
        .iter()
        .filter_map(|t| Some((doc.connection_points().get(t)?.label.as_ref()?.to_string(), level_of(doc, *t).0)))
        .filter(|at| !left.contains(at))
        .collect();
    for (_, b) in s.blocks() {
        let at = b.label.to_string();
        for (n, v) in b.levels.iter().filter(|(n, _)| gone.contains(&(at.clone(), u32::from(**n)))) {
            notes.push(format!("{tag}: the label {v} of {at} level {n} removed with its terminal; U brings it back."));
        }
        if let Some(f) = b.fuse()
            && gone.iter().any(|(l, _)| *l == at)
            && !left.iter().any(|(l, _)| *l == at)
        {
            notes.push(format!("{tag}: {} ({f}) removed with its terminal; U brings it back.", rating_key(&at)));
        }
    }
    notes
}

/// One position of a strip.
#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub label: String,
    pub ty: &'static BlockType,
    /// Drawn levels: level → its terminals (one, or in and out; more when drawn twice).
    pub levels: BTreeMap<u32, Vec<ConnectionPointId>>,
    /// Another type's symbols draw some of its levels (`position-mixed`).
    pub mixed: Vec<ConnectionPointId>,
}

impl Position {
    /// Whether level `n` is drawn.
    pub fn has(&self, n: u32) -> bool {
        self.levels.contains_key(&n)
    }

    /// Every terminal of the position.
    pub fn connection_points(&self) -> impl Iterator<Item = ConnectionPointId> + '_ {
        self.levels.values().flatten().copied()
    }
}

/// The positions of strip `c` a symbol draws, in rail order.
pub fn positions(doc: &Document, c: DeviceId) -> Vec<Position> {
    let mut by_label: BTreeMap<String, Vec<ConnectionPointId>> = BTreeMap::new();
    for (t, x) in doc.connection_points_of(c) {
        if let Some(l) = &x.label {
            by_label.entry(l.to_string()).or_default().push(t);
        }
    }
    let mut out: Vec<Position> = by_label
        .into_iter()
        .map(|(label, ts)| {
            let first = ts.iter().min().copied();
            let ty = first.map_or_else(feedthrough, |t| type_of_connection_point(doc, t));
            let mut levels: BTreeMap<u32, Vec<ConnectionPointId>> = BTreeMap::new();
            let mut mixed = Vec::new();
            for t in ts {
                levels.entry(level_of(doc, t).0).or_default().push(t);
                if !std::ptr::eq(type_of_connection_point(doc, t), ty) {
                    mixed.push(t);
                }
            }
            Position { label, ty, levels, mixed }
        })
        .collect();
    let rail = super::items::rail(doc, c);
    out.sort_by_cached_key(|p| rail.key(&p.label));
    out
}

/// The labels of strip `c`'s fuse positions (the positions a `rating.<p>` names).
pub(crate) fn fuse_positions(doc: &Document, c: DeviceId) -> BTreeSet<String> {
    positions(doc, c).into_iter().filter(|p| p.ty.key == StarterKey::TerminalBlockFuse).map(|p| p.label).collect()
}

/// The position groups the numbering planner numbers: terminals with one
/// label, split where a level is drawn twice (the second drawing is a group of its own).
pub(crate) fn position_groups(doc: &Document, c: DeviceId) -> Vec<Vec<ConnectionPointId>> {
    let mut out = Vec::new();
    for p in positions(doc, c) {
        let mut main: Vec<ConnectionPointId> = Vec::new();
        for ts in p.levels.values() {
            let mut drawn = drawings(doc, ts).into_iter();
            main.extend(drawn.next().unwrap_or_default());
            out.extend(drawn);
        }
        out.push(main);
    }
    out
}

/// A level's terminals by drawing: one group per symbol that shows them (its clamps), in the order of their lowest
/// ID. Terminals no symbol shows are grouped in twos, in ID order.
pub(crate) fn drawings(doc: &Document, ts: &[ConnectionPointId]) -> Vec<Vec<ConnectionPointId>> {
    let mut by_symbol: BTreeMap<RepresentationId, Vec<ConnectionPointId>> = BTreeMap::new();
    let mut unshown: Vec<ConnectionPointId> = Vec::new();
    for t in ts {
        match doc.representations_showing(*t).next() {
            Some((rid, _)) => by_symbol.entry(rid).or_default().push(*t),
            None => unshown.push(*t),
        }
    }
    unshown.sort();
    let mut groups: Vec<Vec<ConnectionPointId>> = by_symbol.into_values().collect();
    groups.extend(unshown.chunks(usize::from(CLAMPS)).map(<[ConnectionPointId]>::to_vec));
    groups.sort_by_key(|g| g.iter().min().copied());
    groups
}

/// The spare positions of strip `c`, in rail order.
pub(crate) fn spares(doc: &Document, c: DeviceId) -> Vec<(String, &'static BlockType)> {
    use crate::terminal_strips::strip_model::{listed, spare_positions};
    let Some((s, offer)) = crate::terminal_strips::strip_of(doc, c).and_then(|s| Some((s, crate::terminal_strips::Offer::of_entries(&s.offer)?)))
    else {
        return Vec::new();
    };
    let drawn = positions(doc, c);
    let at: Vec<(&str, &'static BlockType)> = drawn.iter().map(|p| (p.label.as_str(), p.ty)).collect();
    let mut out = spare_positions(&offer, &at, &listed(s));
    let rail = crate::terminal_strips::items::rail(doc, c);
    out.sort_by_cached_key(|(l, _)| rail.key(l));
    out
}

/// The highest whole-number position label of strip `c`.
pub fn highest_number(doc: &Document, c: DeviceId) -> u64 {
    doc.connection_points_of(c).filter_map(|(_, t)| t.label.as_deref()?.parse::<u64>().ok()).filter(|n| *n < 1_000_000).max().unwrap_or(0)
}

/// Positions chosen for levels within one transaction.
#[derive(Debug, Default, Clone)]
pub struct Chooser {
    /// The strip (`None`: a new one) and its positions before the transaction.
    strip: Option<DeviceId>,
    drawn: Vec<Position>,
    /// (position, level) taken by this transaction.
    taken: BTreeSet<(String, u32)>,
    /// Positions this transaction made, with their type.
    made: BTreeMap<String, &'static BlockType>,
    next: u64,
    /// The strip's spares, in rail order.
    spare: Vec<(String, &'static BlockType)>,
}

impl Chooser {
    /// Start for strip `c` (`None`: a new strip).
    pub fn new(doc: &Document, c: Option<DeviceId>) -> Chooser {
        Chooser {
            strip: c,
            drawn: c.map(|c| positions(doc, c)).unwrap_or_default(),
            next: c.map_or(0, |c| highest_number(doc, c)) + 1,
            spare: c.map(|c| spares(doc, c)).unwrap_or_default(),
            ..Chooser::default()
        }
    }

    /// The spare of type `t` a new terminal takes; none when the strip has none left.
    fn spare_of(&self, t: &BlockType) -> Option<String> {
        let mut free = self.spare.iter().filter(|(l, ty)| std::ptr::eq(*ty, t) && !self.made.contains_key(l)).map(|(l, _)| l);
        let first = free.clone().next()?;
        let after = |l: &&String| l.parse::<u64>().is_ok_and(|n| n >= self.next);
        Some(free.find(after).unwrap_or(first).clone())
    }

    /// The position for a level `n` of type `t` (`None`: a whole terminal, always new): the named
    /// position (a number makes the next new ones count on from it), else the lowest of that type with level `n` free,
    /// else a new one: the number after the last one drawn, unless the strip has spares of the type and that is none of
    /// them; then the first of those after it on the rail, or the first.
    ///
    /// # Errors
    /// A named position of another type, or whose level is drawn, in words with the way out.
    pub fn choose(&mut self, doc: &Document, t: &'static BlockType, n: Option<u32>, named: Option<&str>) -> Result<String, CmdError> {
        let (c, ps) = (self.strip, self.drawn.clone());
        let tag = c.map(|c| crate::devices::tags::tag_words(doc, c)).unwrap_or_default();
        let new = |me: &mut Chooser| {
            if let Some(label) = me.spare_of(t) {
                me.next = label.parse::<u64>().map_or(me.next, |n| n.saturating_add(1));
                me.made.insert(label.clone(), t);
                return label;
            }
            let mut label = me.next.to_string();
            while ps.iter().any(|p| p.label == label) || me.made.contains_key(&label) {
                me.next += 1;
                label = me.next.to_string();
            }
            me.next += 1;
            me.made.insert(label.clone(), t);
            label
        };
        let Some(n) = n else {
            if let Some(name) = named {
                let name = name.trim();
                if ps.iter().any(|p| p.label == name) || self.made.contains_key(name) {
                    return Err(CmdError::refused(format!(
                        "{tag}:{name} is already drawn. A whole terminal makes a new position; press Enter for the next one."
                    )));
                }
                self.made.insert(name.to_string(), t);
                return Ok(name.to_string());
            }
            return Ok(new(self));
        };
        let free = |me: &Chooser, label: &str, ty: &BlockType, has: bool| std::ptr::eq(ty, t) && !has && !me.taken.contains(&(label.to_string(), n));
        let label = match named.map(str::trim).filter(|x| !x.is_empty()) {
            Some(name) => {
                if let Some(p) = ps.iter().find(|p| p.label == name) {
                    if !std::ptr::eq(p.ty, t) {
                        return Err(CmdError::refused(format!(
                            "{tag}:{name} is a {} and this is a {}. Pick another position, or Enter for the next free one.",
                            p.ty.name.to_lowercase(),
                            t.name.to_lowercase()
                        )));
                    }
                    if p.has(n) || self.taken.contains(&(name.to_string(), n)) {
                        let lvl = c.map_or_else(|| n.to_string(), |c| level_name(doc, c, t, n));
                        let already = if t.multi() { format!(" and its level {lvl} is") } else { ", already".to_string() };
                        let where_ = p
                            .levels
                            .get(&n)
                            .and_then(|v| v.first())
                            .and_then(|x| doc.representations_showing(*x).next())
                            .map_or_else(String::new, |(_, r)| format!(" on {}", crate::references::cables::page_words(doc, r.page)));
                        return Err(CmdError::refused(format!(
                            "{tag}:{name} is a {}{already} drawn{where_}. Pick another position, or Enter for the next free one.",
                            t.name.to_lowercase()
                        )));
                    }
                    name.to_string()
                } else if let Some(ty) = self.made.get(name) {
                    if !std::ptr::eq(*ty, t) || self.taken.contains(&(name.to_string(), n)) {
                        return Err(CmdError::refused(format!(
                            "{tag}:{name} is taken in this placement. Pick another position, or Enter for the next free one."
                        )));
                    }
                    name.to_string()
                } else {
                    if name.chars().count() > MAX_POSITION_CHARS || name.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
                        return Err(CmdError::refused(format!("A position label is 1 to {MAX_POSITION_CHARS} characters, without spaces.")));
                    }
                    self.made.insert(name.to_string(), t);
                    if let Ok(x) = name.parse::<u64>() {
                        self.next = x.saturating_add(1);
                    }
                    name.to_string()
                }
            }
            None => {
                let existing = ps.iter().find(|p| free(self, &p.label, p.ty, p.has(n))).map(|p| p.label.clone());
                let made = self.made.iter().filter(|(l, ty)| free(self, l, ty, false)).map(|(l, _)| l.clone()).min_by_key(|l| natural_key(l));
                match (existing, made) {
                    (Some(a), Some(b)) => {
                        if natural_key(&a) <= natural_key(&b) {
                            a
                        } else {
                            b
                        }
                    }
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => new(self),
                }
            }
        };
        self.taken.insert((label.clone(), n));
        Ok(label)
    }
}

/// A typed jumper bar value with level names (`1.N-3.N`) written with level numbers (`1.2-3.2`), by
/// the names of each position's type on strip `c` (names are accepted when typed and stored
/// as numbers, so renaming a level never breaks a jumper bar). An end that already reads as a level, or
/// whose name no type of its position has, is left as typed. A name containing `-` (the sensor
/// terminal's `-`) is written by its number.
pub(crate) fn jumper_bar_names_to_numbers(doc: &Document, c: DeviceId, text: &str) -> String {
    if text.chars().count() > ecad_model::connectivity::jumper_bars::MAX_TEXT_CHARS {
        return text.to_string();
    }
    let ps = positions(doc, c);
    // An end by its level's name (`1.N` -> `1.2`); `None` when it names no level of a position.
    let named = |e: &str| -> Option<String> {
        let e = e.trim();
        let (pos, tail) = e.rsplit_once('.')?;
        if ecad_model::connectivity::jumper_bars::split_level(e).is_ok_and(|(_, l)| l.is_some()) {
            return None;
        }
        let p = ps.iter().find(|p| p.label == pos)?;
        level_names(doc, c, p.ty).iter().position(|n| n.eq_ignore_ascii_case(tail)).map(|i| format!("{pos}.{}", i + 1))
    };
    let end = |e: &str| named(e).unwrap_or_else(|| e.trim().to_string());
    text.split(',')
        .map(|item| {
            // A level may itself be named `-` (a sensor terminal's `1.-`, `2.1-`), so the range sign is the `-` that
            // leaves a level name on a side; a whole item that names a level has no range.
            if let Some(n) = named(item) {
                return n;
            }
            let cuts = || item.match_indices('-').map(|(i, _)| (&item[..i], &item[i + 1..]));
            let cut = cuts()
                .find(|(a, b)| !a.trim().is_empty() && !b.trim().is_empty() && (named(a).is_some() || named(b).is_some()))
                .or_else(|| cuts().next());
            match cut {
                Some((a, b)) => format!("{}-{}", end(a), end(b)),
                None => end(item),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// When jumper bar value `text` on strip `c` names an end like `2.1` while a position labelled `2.1`
/// exists: `Jumper bar -X01 2.1 (position 2, level 1); position 2.1 is written 2.1.1.`
pub(crate) fn dotted_position_words(doc: &Document, c: DeviceId, text: &str) -> Option<String> {
    ecad_model::connectivity::jumper_bars::parse(text).ok()?;
    let labels: BTreeSet<String> = doc.connection_points_of(c).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect();
    let mut words = Vec::new();
    // The ends as written: the text read is typed, and keeps no trace of a level written as `.1`.
    for item in text.split(',') {
        let ends: Vec<&str> = match item.split_once('-') {
            Some((a, b)) => vec![a.trim(), b.trim()],
            None => vec![item.trim()],
        };
        for e in ends {
            let Ok((pos, Some((n, _)))) = ecad_model::connectivity::jumper_bars::split_level(e) else { continue };
            if labels.contains(e) {
                words.push(format!("{e} (position {pos}, level {n}); position {e} is written {}", jumper_bar_end(e, 1, None)));
            }
        }
    }
    (!words.is_empty()).then(|| format!("Jumper bar {} {}.", crate::devices::tags::tag_words(doc, c), words.join("; ")))
}

/// Where each level of a symbol of strip `c` sits, keyed by the definition keys it shows (the
/// whole terminal: every level).
pub fn rep_type(doc: &Document, r: &ecad_model::Representation) -> Option<(&'static BlockType, Option<u32>)> {
    let Subject::Device(_) = r.subject else { return None };
    of_starter(crate::devices::tags::rep_starter(doc, r)?.key)
}

/// A terminal's name: its label, or `terminal <first 8 hex digits>`.
pub fn connection_point_name(doc: &Document, t: ConnectionPointId) -> String {
    // A strip level's shown label (`1.L`, or its own label).
    match crate::terminal_strips::terminal_blocks::shown_label(doc, t) {
        Some(l) => l,
        None => format!("connection point {}", short(&t.hex())),
    }
}

/// The stored label of a terminal: a strip terminal's **position**, what jumper bars,
/// accessories and renumbering name. [`connection_point_name`] is what a person sees.
pub fn position_label(doc: &Document, t: ConnectionPointId) -> String {
    match doc.connection_points().get(&t).and_then(|x| x.label.as_ref().map(ToString::to_string)) {
        Some(l) => l,
        None => format!("connection point {}", short(&t.hex())),
    }
}

/// The first index of a level's tick parts among its symbol's derived parts (clear of its reference parts).
pub const TICK_INDEX: u32 = 1 << 20;

/// The level marks on `page`: for each symbol of one level of a terminal block whose level label is not shown (its
/// symbol is not in `labelled`), the PE level's earth mark beside its circle, or another level of a multi-level
/// block's n strokes above it, turned and mirrored with the symbol. A shown label names the level, so a labelled
/// level has none, nor any one-level terminal: a PE terminal's mark is part of its symbol. An earth mark a jumper bar would run through is lower, where the
/// hidden label would be.
pub fn level_ticks(doc: &Document, page: ecad_model::PageId, labelled: &BTreeSet<RepresentationId>) -> Vec<crate::references::devices::table::Part> {
    use crate::references::devices::table::{Part, Shape};
    let mut out = Vec::new();
    let mut bars: Option<Vec<(Pt, Pt)>> = None;
    for (rid, r) in doc.representations_on(page) {
        if labelled.contains(&rid) || r.form != ecad_model::Form::Symbol {
            continue;
        }
        let Some((t, Some(n))) = crate::devices::tags::rep_starter(doc, r).and_then(|s| of_starter(s.key)) else { continue };
        let Some((_, pl)) = crate::devices::tags::rep_definition(doc, r) else { continue };
        if !t.multi() {
            continue;
        }
        let marks = if t.pe_level == Some(n) {
            let bars = bars.get_or_insert_with(|| {
                crate::terminal_strips::jumper_bars::parts_on_page(doc, page).into_iter().filter(|p| p.dot.is_none()).map(|p| (p.a, p.b)).collect()
            });
            // A bar runs along the row or down it, so on the mark's middle when it is on the mark.
            let (from, to) = (pl.apply(p(2.5, 0.0)), pl.apply(p(3.9, 0.0)));
            let within = |a: f64, b: f64, lo: f64, hi: f64| lo.min(hi) - 1e-6 <= a.max(b) && a.min(b) <= lo.max(hi) + 1e-6;
            let met = bars.iter().any(|(a, b)| within(a.x, b.x, from.x, to.x) && within(a.y, b.y, from.y, to.y));
            pe_mark(if met { -2.0 } else { 0.0 })
        } else {
            ticks(n)
        };
        for (i, g) in marks.into_iter().enumerate() {
            let Primitive::Line { a, b } = g else { continue };
            let (a, b) = (pl.apply(a), pl.apply(b));
            if a.is_finite() && b.is_finite() {
                let index = TICK_INDEX + u32::try_from(i).unwrap_or(0);
                out.push(Part { rep: rid, index, shape: Shape::Line(a, b), aci: None, row: None, bar: false, place: false });
            }
        }
    }
    out
}
