//! The terminals along each edge of a device's front, in the order they are printed on it: a line of labels an edge. A front has those that the
//! device's symbols give a place or that a person typed, and no others.
//!
//! # Semantics
//! - A line reads as the device does: from the left, or from the top on a left or right edge, the row at the edge first. `|` starts the
//!   next row inwards and `-` is a gap: `1/L1 3/L2 5/L3 13NO | A1 - - A2`. A label with a space or a `|` in it, or one that is just `-`,
//!   is in quotation marks: `"-"`.
//! - While no point has a seat ([`ecad_model::Seat`]), on the device or by its symbols ([`ecad_model::PanelSide`]), every edge is Auto: what the
//!   drawing suggests, and not printed ([`printed`]). The points above their symbol's middle are along the top and those below it along the
//!   bottom, each symbol's from the left. Nothing is stored.
//! - Where the symbols of the device say where their terminals are, an edge nobody typed is as they say. A line typed on the device replaces
//!   what they say of that edge.
//! - Once one point has a seat, a point with none is not placed: it is on no edge, and is named with the edge that the drawing suggests for
//!   it. One it suggests no edge for is named with the first line that has terminals.
//! - Two points on one place, as two people's edits may leave them, stand on the next free places.
//! - A terminal strip has an order of its own ([`crate::terminal_strips`]) and no lines here.
//!
//! This module excludes how a front is drawn (the engine's `panel::draw`).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{ConnectionPoint, ConnectionPointId, DeviceEdge, DeviceId, Document, Op, Seat};

use crate::checks::Sentence;
use crate::devices::tags::tag_words;
use crate::error::CmdError;

/// The edges in the order they are listed, each with the `setprop` key of its line.
pub const EDGES: [(DeviceEdge, &str); 4] = [
    (DeviceEdge::Top, "terminals_top"),
    (DeviceEdge::Bottom, "terminals_bottom"),
    (DeviceEdge::Left, "terminals_left"),
    (DeviceEdge::Right, "terminals_right"),
];

/// The edge whose line `key` is.
pub fn edge_of(key: &str) -> Option<DeviceEdge> {
    EDGES.iter().find(|(_, k)| *k == key).map(|(e, _)| *e)
}

/// Who says what stands along an edge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum From {
    /// A person, on the device.
    #[default]
    Typed,
    /// The symbols of the device.
    Symbol,
    /// Nobody: what the drawing suggests, or nothing once another edge has terminals.
    Auto,
}

/// The terminals along one edge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    pub from: From,
    /// The labels by row, inwards from the edge, and by place in it, each counted from 0.
    pub rows: BTreeMap<u8, BTreeMap<u16, String>>,
    /// The points on no edge that belong here by their symbols.
    pub not_placed: Vec<String>,
}

impl Line {
    /// How many places its longest row has.
    pub fn places(&self) -> u16 {
        self.rows.values().filter_map(|r| r.last_key_value()).map(|(n, _)| n + 1).max().unwrap_or(0)
    }

    /// Puts `label` at `place` of `row`, or at the next place there that is free.
    fn put(&mut self, row: u8, place: u16, label: &str) {
        let row = self.rows.entry(row).or_default();
        let mut at = place;
        while row.get(&at).is_some_and(|l| l != label) {
            at += 1;
        }
        row.insert(at, label.to_string());
    }

    /// It as it is typed.
    pub fn typed(&self) -> String {
        let last = self.rows.last_key_value().map(|(n, _)| *n);
        let row = |n: u8| {
            let Some(row) = self.rows.get(&n) else { return GAP.to_string() };
            let end = row.last_key_value().map_or(0, |(n, _)| *n);
            (0..=end).map(|p| row.get(&p).map_or_else(|| GAP.to_string(), |l| quoted(l))).collect::<Vec<_>>().join(" ")
        };
        last.map(|last| (0..=last).map(row).collect::<Vec<_>>().join(" | ")).unwrap_or_default()
    }

    /// The labels that are not placed, as they are typed.
    pub fn missing(&self) -> String {
        self.not_placed.iter().map(|l| quoted(l)).collect::<Vec<_>>().join(" ")
    }
}

const GAP: &str = "-";
const QUOTE: char = '"';

/// `label` as it is typed in a line.
fn quoted(label: &str) -> String {
    let plain = !label.is_empty() && label != GAP && !label.contains(|c: char| c.is_whitespace() || c == '|' || c == QUOTE);
    if plain { label.to_string() } else { format!("{QUOTE}{}{QUOTE}", label.replace(QUOTE, "\"\"")) }
}

/// A typed line as its rows of labels, `None` for a gap.
fn read(text: &str) -> Vec<Vec<Option<String>>> {
    let mut rows = vec![Vec::new()];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '|' {
            rows.push(Vec::new());
            continue;
        }
        if c.is_whitespace() {
            continue;
        }
        let mut label = String::new();
        if c == QUOTE {
            while let Some(c) = chars.next() {
                if c != QUOTE {
                    label.push(c);
                } else if chars.next_if_eq(&QUOTE).is_some() {
                    label.push(QUOTE);
                } else {
                    break;
                }
            }
        } else {
            label.push(c);
            while let Some(c) = chars.next_if(|c| !c.is_whitespace() && *c != '|') {
                label.push(c);
            }
        }
        if let Some(row) = rows.last_mut() {
            row.push((c == QUOTE || label != GAP).then_some(label));
        }
    }
    rows
}

/// The labelled points of device `d` that its symbols put on the top edge, and on the bottom one, each edge from the left.
fn by_symbols(doc: &Document, d: DeviceId) -> [Vec<(ConnectionPointId, String)>; 2] {
    let (mut top, mut bottom): (Vec<(ConnectionPointId, String)>, Vec<_>) = (Vec::new(), Vec::new());
    for (_, rep) in doc.representations_of(ecad_model::Subject::Device(d)).filter(|(_, r)| r.form == ecad_model::Form::Symbol) {
        let mut points = crate::references::devices::classify::connection_point_points(doc, d, rep);
        let (lo, hi) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (_, p)| (lo.min(p.y), hi.max(p.y)));
        let mid = (lo + hi) / 2.0;
        points.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        for (t, p) in points {
            let Some(label) = label(doc, t) else { continue };
            let edge = if p.y > mid + LEVEL {
                &mut top
            } else if p.y < mid - LEVEL {
                &mut bottom
            } else {
                continue;
            };
            if !edge.iter().any(|(x, _)| *x == t) {
                edge.push((t, label));
            }
        }
    }
    [top, bottom]
}

/// The places that the symbols of device `d` give its points, each point's by the first symbol that gives it one.
fn by_panel_sides(doc: &Document, d: DeviceId) -> BTreeMap<ConnectionPointId, Seat> {
    let mut out = BTreeMap::new();
    for (_, rep) in doc.representations_of(ecad_model::Subject::Device(d)).filter(|(_, r)| r.form == ecad_model::Form::Symbol) {
        let Some(def) = doc.rep_definition(rep).filter(|def| !def.panel.seats.is_empty()) else { continue };
        for (t, at) in doc.points_of_symbol(rep) {
            let point = def.connection_points.iter().find(|p| p.at == at);
            if let Some(seat) = point.and_then(|p| def.panel.seats.get(&p.key)) {
                out.entry(t).or_insert(*seat);
            }
        }
    }
    out
}

/// Two points no further apart than this up and down are level, page units.
const LEVEL: f64 = 1e-6;

fn label(doc: &Document, t: ConnectionPointId) -> Option<String> {
    doc.connection_points().get(&t)?.label.as_ref().map(ToString::to_string)
}

/// The terminals printed along each edge of device `d`'s front, in the order of [`EDGES`]: those a symbol gives a place or a person typed.
pub fn printed(doc: &Document, d: DeviceId) -> [Line; 4] {
    lines(doc, d).map(|l| if l.from == From::Auto { Line { from: From::Auto, ..Line::default() } } else { l })
}

/// The terminals along each edge of device `d`, in the order of [`EDGES`], with what the drawing suggests while nobody has said any.
pub fn lines(doc: &Document, d: DeviceId) -> [Line; 4] {
    let mut seated: BTreeMap<DeviceEdge, Vec<(Seat, String)>> = BTreeMap::new();
    let mut waiting: Vec<(ConnectionPointId, String)> = Vec::new();
    for (t, x) in doc.connection_points_of(d) {
        let Some(label) = x.label.as_ref().map(ToString::to_string) else { continue };
        match x.seat {
            Some(s) => seated.entry(s.edge()).or_default().push((s, label)),
            None => waiting.push((t, label)),
        }
    }
    let said = by_panel_sides(doc, d);
    let [top, bottom] = by_symbols(doc, d);
    let mut nowhere = waiting.clone();
    nowhere.retain(|(t, _)| !said.contains_key(t) && !top.iter().chain(&bottom).any(|(x, _)| x == t));
    let is_said = !seated.is_empty() || waiting.iter().any(|(t, _)| said.contains_key(t));
    EDGES.map(|(edge, _)| {
        let own = match edge {
            DeviceEdge::Top => top.as_slice(),
            DeviceEdge::Bottom => bottom.as_slice(),
            DeviceEdge::Left | DeviceEdge::Right => &[],
        };
        let mut theirs: Vec<(Seat, String)> =
            waiting.iter().filter_map(|(t, l)| Some((*said.get(t).filter(|s| s.edge() == edge)?, l.clone()))).collect();
        theirs.sort();
        let own = own.iter().filter(|(t, _)| !said.contains_key(t) && waiting.iter().any(|(x, _)| x == t)).map(|(_, l)| l.clone());
        // A label two points have is printed once.
        let mut seen = BTreeSet::new();
        let own = own.filter(|l| seen.insert(l.clone()));
        let from = match () {
            () if seated.contains_key(&edge) => From::Typed,
            () if !theirs.is_empty() => From::Symbol,
            () => From::Auto,
        };
        let mut line = Line { from, ..Line::default() };
        if !is_said {
            (0..).zip(own).for_each(|(n, l)| line.put(0, n, &l));
            return line;
        }
        let here = match from {
            From::Typed => seated.remove(&edge).unwrap_or_default(),
            From::Symbol | From::Auto => std::mem::take(&mut theirs),
        };
        line.not_placed = theirs.into_iter().map(|(_, l)| l).chain(own).collect();
        if from != From::Auto {
            line.not_placed.extend(std::mem::take(&mut nowhere).into_iter().map(|(_, l)| l));
        }
        let mut here = here;
        here.sort();
        for (s, l) in here {
            line.put(s.row() - 1, s.place() - 1, &l);
        }
        line
    })
}

/// The points of device `d` with a label, by label.
fn labelled(doc: &Document, d: DeviceId) -> BTreeMap<String, Vec<ConnectionPointId>> {
    let mut out: BTreeMap<String, Vec<ConnectionPointId>> = BTreeMap::new();
    for (t, _) in doc.connection_points_of(d) {
        if let Some(l) = label(doc, t) {
            out.entry(l).or_default().push(t);
        }
    }
    out
}

/// The label among `known` that `typed` is: the same one, else the only one the same but for capitals.
fn known_as<'a>(known: &'a BTreeMap<String, Vec<ConnectionPointId>>, typed: &str) -> Option<&'a str> {
    if let Some((l, _)) = known.get_key_value(typed) {
        return Some(l);
    }
    let mut like = known.keys().filter(|l| l.to_lowercase() == typed.to_lowercase());
    like.next().filter(|_| like.next().is_none()).map(String::as_str)
}

/// The changes that give `edge` of device `d` the line `typed`; `None` makes it Auto again. A label the device does not have leaves a gap
/// ([`left_out`]). Several points of one label are taken in turn as it is typed, the last time all that are left.
///
/// # Errors
/// A terminal strip; a line that names no point of the device; more rows or places than an edge has.
pub fn typed(doc: &Document, d: DeviceId, edge: DeviceEdge, typed: Option<&str>) -> Result<Vec<Op>, CmdError> {
    let tag = || tag_words(doc, d);
    if crate::terminal_strips::strip_of(doc, d).is_some() {
        return Err(CmdError::refused(format!("{}: a terminal strip has the order of its positions.", tag())));
    }
    let mut seats: BTreeMap<ConnectionPointId, Seat> = BTreeMap::new();
    if let Some(text) = typed.map(str::trim).filter(|t| !t.is_empty()) {
        let rows = read(text);
        let known = labelled(doc, d);
        let mut left = known.clone();
        let mut times: BTreeMap<&str, usize> = BTreeMap::new();
        for l in rows.iter().flatten().flatten().filter_map(|l| known_as(&known, l)) {
            *times.entry(l).or_default() += 1;
        }
        for (r, row) in rows.iter().enumerate() {
            for (p, l) in row.iter().enumerate() {
                let Some(l) = l.as_deref().and_then(|l| known_as(&known, l)) else { continue };
                let seat = u8::try_from(r + 1).ok().zip(u16::try_from(p + 1).ok()).and_then(|(r, p)| Seat::new(edge, r, p));
                let seat =
                    seat.ok_or_else(|| CmdError::refused(format!("An edge has at most {} rows of {} places.", Seat::MAX_ROW, Seat::MAX_PLACE)))?;
                let (Some(points), Some(times)) = (left.get_mut(l), times.get_mut(l)) else { continue };
                *times -= 1;
                let take = if *times == 0 { points.len() } else { points.len().min(1) };
                seats.extend(points.drain(..take).map(|t| (t, seat)));
            }
        }
        if seats.is_empty() {
            let all = known.keys().map(|l| quoted(l)).collect::<Vec<_>>().join(" ");
            let all = if all.is_empty() { "It has no labelled connection point.".to_string() } else { format!("It has {all}.") };
            return Err(CmdError::refused(format!("The line names no connection point of {}. {all} Empty it for Auto.", tag())));
        }
    }
    let change = |(id, x): (ConnectionPointId, &ConnectionPoint)| {
        let seat = seats.get(&id).copied().or(x.seat.filter(|s| s.edge() != edge));
        (seat != x.seat).then(|| Op::ModifyConnectionPoint { id, before: x.clone(), after: ConnectionPoint { seat, ..x.clone() } })
    };
    Ok(doc.connection_points_of(d).filter_map(change).collect())
}

/// What of the line `typed` for an edge of `devices` was not stored: the labels one of them does not have, each named once.
pub fn left_out(doc: &Document, devices: &[DeviceId], typed: &str) -> Option<Sentence> {
    let rows = read(typed);
    let mut out: Vec<String> = Vec::new();
    for d in devices {
        let known = labelled(doc, *d);
        for l in rows.iter().flatten().flatten().filter(|l| known_as(&known, l).is_none()) {
            let l = quoted(l);
            if !out.contains(&l) {
                out.push(l);
            }
        }
    }
    (!out.is_empty()).then(|| Sentence::new("Not on the device, so left as a gap: {labels}").with("labels", out.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there_and_back(text: &str) -> String {
        let mut line = Line::default();
        for (r, row) in read(text).into_iter().enumerate() {
            for (p, l) in row.into_iter().enumerate() {
                if let Some(l) = l {
                    line.put(r as u8, p as u16, &l);
                }
            }
        }
        line.typed()
    }

    #[test]
    fn a_line_reads_back_as_it_was_typed() {
        for text in ["1/L1 3/L2 5/L3 13NO | A1 - - A2", "\"-\" \"+ 24 V\" \"a|b\" \"a \"\"b\"\"\"", "A1 | - | A2", "- - 5"] {
            assert_eq!(there_and_back(text), text);
        }
        assert_eq!(there_and_back("  1  3|A1 -  "), "1 3 | A1", "a gap at the end of a row holds nothing apart");
    }

    #[test]
    fn two_on_one_place_stand_side_by_side() {
        let mut line = Line::default();
        for l in ["A", "B", "B"] {
            line.put(0, 1, l);
        }
        assert_eq!(line.typed(), "- A B");
    }
}
