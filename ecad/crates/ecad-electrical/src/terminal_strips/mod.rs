//! Terminal strips: the terminal plan per strip, derived from the drawing and never stored. A
//! cable's core count is `crate::cables::cores`.
//!
//! # Semantics
//! - A **terminal strip** is a device whose definition is a terminal block starter (`terminal_block`,
//!   `terminal_block_pe`); each terminal block is one symbol with a connection point on each side of its circle (N and W
//!   its clamp 1, S and E its clamp 2). A terminal block is PE when its connection points are protective earth points (stored on the point, set
//!   from `terminal_block_pe` when it is placed); anything else is feed-through.
//! - The strip's **offer** is its typed count per terminal type (`TerminalStrip::offer`), written and shown as
//!   `12` or `12+2PE`: feed-through positions, then PE positions (`12+2PE` is 14 positions; a BOM of 12
//!   feed-through and 2 PE). Positions with no drawn terminal block are **spare**. A type is named by its library
//!   entry ([`terminal_blocks::type_ref`]); an entry this program's catalogue does not have offers nothing.
//! - A conductor whose two ends are on two terminal blocks of one strip is a **bridge**. Every other
//!   conductor on a terminal block is listed under the **clamp** it lands on, read from its connection point's key;
//!   nothing about it is guessed from locations, cables or the drawing's directions.
//! - Nothing here is refused because of a check; it is flagged.
//! - A strip's rows are its **levels**, grouped by position in plan order
//!   ([`crate::terminal_strips::terminal_blocks::positions`]); a position whose type has more levels than are drawn
//!   shows them as **free** rows; spare positions come per type from the offer (`12+2PE+4x3`), each
//!   with its type's levels. Counts (`drawn`, `spare`) and BOM quantities are in positions.
//!
//! # Update map
//! [`strip_model::Strips`] lives inside `crate::reports::kept::ReportModels` and is updated with it from the same
//! [`crate::reports::Scope`], after the device, wire and cable rows:
//!
//! | In scope (from the ops) | Recomputed |
//! | --- | --- |
//! | a device that is a strip (its create, delete, terminals, symbols, items, properties) | that strip |
//! | a device or tagless component (tag, location, continuation name) | the strips whose rows end on it (`Strips::far`) |
//! | a conductor (create, delete, attach, route, properties) and its net mates (wire numbers) | the strips it was on (kept) and is on now |
//! | a cable (create, delete, members, properties) | the strips its members were on (kept) and are on now |
//! | a page whose number or position changed (`SetProperty` number, book order, the sheet) | the strips with terminals on it (their Place) |
//! | a strip's typed data (jumper bars, accessories, parts, offer, level labels, fuse ratings: its `ModifyDevice`) or its `terminal_block.*` properties: a device in scope | that strip |
//! | project `terminal_block.level.separator` or `terminal_block.<code>.levels` | the strips inheriting it (`inherits`, recorded only by strips with a multi-level position): rebuilt |
//! | project `terminal_block.<code>.description` | the strips inheriting it: their type part data and accessories only ([`strip_model::Strips::recompute_acc`]) |
//! | `SetProjectSettings` changing the strip defaults (`ProjectSettings.strips`) | every strip: its type part data and accessories only |
//! | a fuse terminal device created, changed or deleted | the `fuse-device` set ([`strip_model::Strips::note_devices`]) |
//! | anything else | nothing |
//!
//! A full build happens only with the report models: open, reload, first show.

pub mod accessories;
pub mod checks;
pub mod commands;
pub(crate) mod hover;
pub mod items;
pub mod jumper_bars;
pub mod numbering;
pub mod pages;
pub mod parts;
pub mod strip_model;
pub mod terminal_blocks;

use std::collections::BTreeSet;

use ecad_model::{ConnectionPointId, DeviceId, Document, End, PageId, Pt, RepresentationId, Subject, WireId};

use crate::CmdError;
use crate::cables::cores::*;
use strip_model::{BlockRow, StripData};

/// Most positions a strip offers.
pub(crate) const MAX_POSITIONS: u32 = 999;

// ---------------------------------------------------------------- strips and terminals

/// Strip `c`'s own data (its type's), when it is a terminal strip.
pub fn strip_of(doc: &Document, c: DeviceId) -> Option<&ecad_model::objects::devices::TerminalStrip> {
    doc.devices().get(&c)?.device_type.as_strip()
}

/// Whether representation `r` draws a PE terminal: a point it shows is a protective earth point
/// (the point's own data, set from its symbol when it was made).
pub(crate) fn rep_is_pe(doc: &Document, r: &ecad_model::Representation) -> bool {
    let ecad_model::Subject::Device(c) = r.subject else { return false };
    crate::devices::merge::shown_connection_points(doc, c, r).iter().any(|(t, _)| doc.connection_points().get(t).is_some_and(|p| p.protective_earth))
}

/// A strip's drawn terminal blocks: (its connection point, its representation, whether PE).
pub fn drawn_connection_points(doc: &Document, c: DeviceId) -> Vec<(ConnectionPointId, RepresentationId, bool)> {
    drawn_at(doc, c).into_iter().map(|(t, rid, pe, _)| (t, rid, pe)).collect()
}

/// A strip's drawn terminal blocks with where each sits on its page, worked out from its own
/// representation (O(the strip's symbols), never a search per block). Each connection point once.
fn drawn_at(doc: &Document, c: DeviceId) -> Vec<(ConnectionPointId, RepresentationId, bool, Option<Pt>)> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (rid, r) in doc.representations_of(Subject::Device(c)) {
        let pe = rep_is_pe(doc, r);
        let placement = crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| pl);
        for (t, p) in crate::devices::merge::shown_connection_points(doc, c, r) {
            let at = match (&r.form, placement) {
                (ecad_model::Form::Symbol, Some(pl)) => Some(pl.apply(p)),
                (ecad_model::Form::Symbol, None) => None,
                (ecad_model::Form::Drawn | ecad_model::Form::Slash { .. }, _) => Some(p),
                (ecad_model::Form::Footprint(_), _) => None,
            };
            if seen.insert(t) {
                out.push((t, rid, pe, at));
            }
        }
    }
    out
}

/// A strip's drawn terminals with the page and point each is drawn at (for jumper bar lines).
pub(crate) fn drawn_points(doc: &Document, c: DeviceId) -> Vec<(ConnectionPointId, RepresentationId, PageId, Pt)> {
    drawn_at(doc, c).into_iter().filter_map(|(t, rid, _, at)| Some((t, rid, doc.representations().get(&rid)?.page, at?))).collect()
}

/// The terminal of a strip a conductor end is on: (strip, terminal).
pub fn strip_of_connection_point(doc: &Document, t: ConnectionPointId) -> Option<DeviceId> {
    let c = doc.connection_points().get(&t)?.device()?;
    strip_of(doc, c).map(|_| c)
}

/// The strip a conductor bridges, when its two ends are on two terminals of one strip.
pub(crate) fn bridge_of(doc: &Document, w: WireId) -> Option<DeviceId> {
    let cond = doc.wires().get(&w)?;
    let (a, b) = (cond.end(End::A), cond.end(End::B));
    if a == b {
        return None;
    }
    let (sa, sb) = (strip_of_connection_point(doc, a)?, strip_of_connection_point(doc, b)?);
    (sa == sb).then_some(sa)
}

/// A strip's offer: positions per terminal type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Offer {
    /// Every position, of every type (`12+2PE+4x3`: 18).
    pub positions: u32,
    /// How many of them are PE.
    pub pe: u32,
    /// Positions per type, in [`crate::terminal_strips::terminal_blocks::TYPES`] order.
    pub counts: crate::terminal_strips::terminal_blocks::Counts,
}

impl Offer {
    /// As written: `12`, `12+2PE`, `12+2PE+4x3` (catalogue order).
    pub fn text(self) -> String {
        crate::terminal_strips::terminal_blocks::counts_text(&self.counts)
    }

    /// As stored: a count per terminal type it offers, in catalogue order.
    pub fn entries(self) -> Vec<ecad_model::objects::devices::TypeCount> {
        crate::terminal_strips::terminal_blocks::count_entries(&self.counts)
    }

    /// Of stored counts: the catalogue's types counted, an entry no catalogue type has left out.
    pub fn of_entries(entries: &[ecad_model::objects::devices::TypeCount]) -> Option<Offer> {
        if entries.is_empty() {
            return None;
        }
        let counts = crate::terminal_strips::terminal_blocks::counts_of(entries);
        let positions = counts.iter().fold(0u32, |a, b| a.saturating_add(*b));
        Some(Offer { positions, pe: counts.get(1).copied().unwrap_or(0), counts })
    }

    /// Positions offered of type `t`.
    pub fn of(&self, t: &crate::terminal_strips::terminal_blocks::BlockType) -> u32 {
        self.counts.get(crate::terminal_strips::terminal_blocks::index_of(t)).copied().unwrap_or(0)
    }

    /// Whether feed-through and PE terminals are counted together against it: it offers no other type and none is among
    /// `drawn`, so a PE terminal may take any of its numbers.
    pub fn counts_together<'a>(&self, mut drawn: impl Iterator<Item = &'a crate::terminal_strips::terminal_blocks::BlockType>) -> bool {
        let types = crate::terminal_strips::terminal_blocks::TYPES.iter();
        types.zip(&self.counts).all(|(t, n)| *n == 0 || t.passes_through()) && drawn.all(|t| t.passes_through())
    }
}

/// Read an offer: `+`-separated `<count><code>` items (`12+2PE+4x3`), spaces ignored, codes
/// case-insensitive.
///
/// # Errors
/// Unreadable text, an unknown code, no positions, or more than [`MAX_POSITIONS`] in all, in
/// words with the way forward.
pub fn parse_offer(text: &str) -> Result<Offer, CmdError> {
    let counts = crate::terminal_strips::terminal_blocks::parse_counts(text)?;
    let positions = counts.iter().fold(0u32, |a, b| a.saturating_add(*b));
    Ok(Offer { positions, pe: counts.get(1).copied().unwrap_or(0), counts })
}

/// The offer Checks' **Offer drawn** writes, as written (`12+2PE`): every type at
/// least its drawn positions; with no type codes, the plain rule (every drawn terminal, PE kept).
pub fn offer_drawn_value(doc: &Document, c: DeviceId) -> String {
    use crate::terminal_strips::terminal_blocks as tt;
    let ps = tt::positions(doc, c);
    let mut drawn: tt::Counts = [0; tt::TYPE_COUNT];
    for p in &ps {
        if let Some(n) = drawn.get_mut(tt::index_of(p.ty)) {
            *n = n.saturating_add(1);
        }
    }
    let offer = offer_of(doc, c);
    let mut counts: tt::Counts = [0; tt::TYPE_COUNT];
    if offer.unwrap_or_default().counts_together(ps.iter().map(|p| p.ty)) {
        let total = u32::try_from(ps.len()).unwrap_or(MAX_POSITIONS).min(MAX_POSITIONS);
        let pe = offer.map_or(0, |o| o.pe).max(drawn.get(1).copied().unwrap_or(0)).min(total);
        if let Some(x) = counts.get_mut(0) {
            *x = total - pe;
        }
        if let Some(x) = counts.get_mut(1) {
            *x = pe;
        }
    } else {
        for (i, x) in counts.iter_mut().enumerate() {
            let offered = offer.and_then(|o| o.counts.get(i).copied()).unwrap_or(0);
            *x = offered.max(drawn.get(i).copied().unwrap_or(0));
        }
    }
    tt::counts_text(&counts)
}

/// A strip's stored offer, if it has one.
pub fn offer_of(doc: &Document, c: DeviceId) -> Option<Offer> {
    Offer::of_entries(&strip_of(doc, c)?.offer)
}

/// The rows a generated `connection_points` sheet needs for `strip` (`None`: every strip): one heading per
/// strip and one per position's conductor line (at least one).
pub(crate) fn plan_lines(s: &StripData) -> usize {
    1 + s.rows.iter().map(|r| r.lines()).sum::<usize>() + s.acc.gap_rows()
}

/// A core label as given: trimmed; empty or only spaces clears it (`None`).
///
/// # Errors
/// Longer than [`crate::cables::words::MAX_CORE_CHARS`] characters, or a control character, in words.
pub(crate) fn core_label(text: Option<&str>) -> Result<Option<String>, CmdError> {
    let Some(t) = text.map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
    if t.chars().any(char::is_control) {
        return Err(CmdError::refused("A core label cannot contain control characters."));
    }
    if t.chars().count() > crate::cables::words::MAX_CORE_CHARS {
        return Err(CmdError::refused(format!("A core label can be at most {} characters.", crate::cables::words::MAX_CORE_CHARS)));
    }
    Ok(Some(t.to_string()))
}

/// A connection point in a sentence: `A1 of -K01` for a device's, the terminal's name for a
/// strip's (`-X01:3`), a connector pin by its half (`-X10.S:3`).
pub fn connection_point_phrase(doc: &Document, t: ConnectionPointId) -> String {
    let name = terminal_blocks::connection_point_name(doc, t);
    if let Some(n) = crate::connectors::pin_name(doc, t) {
        return n;
    }
    match doc.connection_points().get(&t).and_then(|x| x.device()) {
        Some(c) if strip_of(doc, c).is_some() => format!("{}:{name}", crate::devices::tags::tag_words(doc, c)),
        Some(c) => match crate::devices::tags::tag_shown_of(doc, c) {
            Some(tag) => format!("{name} of {tag}"),
            None => name,
        },
        None => name,
    }
}

/// `-X01:3`.
pub fn connection_point_words(doc: &Document, t: ConnectionPointId) -> String {
    let c = doc.connection_points().get(&t).and_then(|x| x.device());
    // A connector pin is named by its half (`-X10.S:3`).
    if let Some(name) = crate::connectors::pin_name(doc, t) {
        return name;
    }
    let tag = c.and_then(|c| crate::devices::tags::tag_shown_of(doc, c)).unwrap_or_else(|| "?".into());
    format!("{tag}:{}", crate::terminal_strips::terminal_blocks::connection_point_name(doc, t))
}

/// Fuse terminal device `c`'s fuse (a `fuse_terminal_block`): its stored
/// [`ecad_model::objects::devices::Protection::FuseTerminalBlock`].
pub fn fuse_terminal_block_of(doc: &Document, c: DeviceId) -> Option<&ecad_model::objects::devices::Fuse> {
    doc.devices().get(&c)?.device_type.as_protection()?.as_fuse_terminal_block()
}

/// Level stagger: level *n* is raised by (*n* − 1) × this.
pub(crate) const STAGGER_MM: f64 = 1.5;

/// How far level `r` is raised.
pub fn raise(r: &BlockRow) -> f64 {
    if r.ty.multi() { f64::from(r.level.saturating_sub(1).min(16)) * STAGGER_MM } else { 0.0 }
}

/// Whether `r` is the first plan row of its position (a marker is drawn once per position).
pub fn first_of_label(s: &StripData, r: &BlockRow) -> bool {
    s.rows.iter().find(|x| x.label == r.label).is_some_and(|x| std::ptr::eq(x, r))
}
