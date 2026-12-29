//! What cutting lines at symbols ([`super::dropped`]) and joining them in line ([`super::facing`]) did, for the replies and in lines for the person.
//!
//! This module reads the document; it changes nothing.

use ecad_model::{ConnectionPointId, Document, RouteId, Subject};

use super::commands::through::{Through, ThroughSymbol};
use super::dropped::Joined;
use super::words::route_wire_words;
use crate::devices::commands::place::{CutWire, InLineWire};

/// The wires `joined` cut, by their names in `doc`, the document before the edit.
pub fn cut_wires(doc: &Document, joined: &Joined) -> Vec<CutWire> {
    joined.cut.iter().map(|(r, _)| CutWire { route: *r, wire: route_wire_words(doc, *r) }).collect()
}

/// Why a symbol that stands on a wire is not wired in.
pub fn not_cut(joined: &Joined) -> Option<String> {
    joined.not_cut.first().map(|(_, _, why)| format!("{}.", why.words()))
}

/// What `joined` did, in lines for the person; `doc` is the document before the edit.
pub fn said(doc: &Document, joined: &Joined) -> Vec<String> {
    let mut names: Vec<String> = cut_wires(doc, joined).into_iter().map(|c| c.wire).collect();
    names.dedup();
    let cut = match names.as_slice() {
        [] => None,
        [one] => Some(format!("Wire {one} is cut at the symbol.")),
        many => Some(format!("Wires {} are cut at the symbol.", many.join(", "))),
    };
    cut.into_iter().chain(not_cut(joined)).collect()
}

/// The wires drawn straight across from a placed symbol, in words; `doc` is the document after the edit.
pub fn in_line(doc: &Document, lines: &[(RouteId, [ConnectionPointId; 2])]) -> Vec<InLineWire> {
    let name = |t| crate::terminal_strips::connection_point_words(doc, t);
    lines
        .iter()
        .map(|(route, [from, to])| InLineWire { route: *route, from: *from, to: *to, words: format!("{} to {}", name(*from), name(*to)) })
        .collect()
}

/// How many wires were drawn straight across, in a line for the person.
pub fn in_line_said(wires: usize) -> Option<String> {
    match wires {
        0 => None,
        1 => Some("1 wire joined in line.".into()),
        n => Some(format!("{n} wires joined in line.")),
    }
}

/// What lines just drawn did at the symbols they run through; `doc` is the document after the edit.
pub fn through(doc: &Document, joined: &Joined) -> Through {
    let tag = |rep| match doc.representations().get(&rep).map(|r| r.subject) {
        Some(Subject::Device(c)) => crate::devices::tags::tag_words(doc, c),
        _ => String::new(),
    };
    Through {
        through: joined.cut.iter().map(|(route, rep)| ThroughSymbol { route: *route, representation: *rep, tag: tag(*rep) }).collect(),
        not_through: joined.not_cut.iter().map(|(rep, _, why)| format!("{} ({}).", why.words(), tag(*rep))).collect(),
    }
}

/// `through` in lines for the person.
pub fn through_said(t: &Through) -> Vec<String> {
    let mut tags: Vec<&str> = t.through.iter().map(|x| x.tag.as_str()).collect();
    tags.sort_unstable();
    tags.dedup();
    let wired = (!tags.is_empty()).then(|| format!("Wired to both sides of {}.", tags.join(", ")));
    wired.into_iter().chain(t.not_through.iter().cloned()).collect()
}
