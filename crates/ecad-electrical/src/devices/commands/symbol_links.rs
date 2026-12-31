//! `linksymbols` and `unlinksymbols`: a mechanical link between symbols of one device
//! ([`ecad_model::objects::symbol_link`]), and the dashed line it draws.
//!
//! # Semantics
//! - Linking names two or more symbols of one device on one page, the leading one first: it keeps the device's tag and
//!   the others' tags are hidden. When the leading symbol is already in a group, the others join that group. A symbol
//!   in another group is refused (unlink it first). One `ModifyDevice`.
//! - Unlinking names any symbol of a group and removes the whole group: the tags come back. One `ModifyDevice`.
//! - The line ([`parts_on_page`]) is worked out on every draw from the group: dashes between each symbol and the
//!   next, from one symbol's edge into the middle of the next (where a contact's blade crosses), horizontal or
//!   vertical as they sit, with one elbow when they are offset both ways. A symbol on another page than the one before it draws no line to it.
//!
//! Excludes: a link between two devices (`linkdevices`, an interlock), and deleting a symbol (the model drops it from
//! its group in the same transaction).

use ecad_model::objects::symbol_link::{MAX_LINKED, SymbolLink};
use ecad_model::{DeviceId, Document, Form, Op, PageId, Pt, RepresentationId, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::tags::tag_words;
use crate::error::CmdError;

/// The layer a symbol link's line is drawn on.
pub const LAYER: &str = "ECAD-LINKS";

/// Refusal of a symbol already in another group.
const ALREADY: &str = "is already linked to other symbols: unlink it first";

/// The device symbol `r` is a symbol of, and its page.
fn symbol_of(doc: &Document, r: RepresentationId) -> Result<(DeviceId, PageId), CmdError> {
    let rep = doc.representations().get(&r).ok_or(CmdError::NotFound(ecad_model::Noun::Symbol))?;
    match rep.subject {
        Subject::Device(c) if rep.form == Form::Symbol => Ok((c, rep.page)),
        _ => Err(CmdError::refused(format!("{r} is not a device's symbol; only a device's own symbols are linked."))),
    }
}

/// The group of device `c` that holds symbol `r`, by index.
fn group_of(doc: &Document, c: DeviceId, r: RepresentationId) -> Option<usize> {
    doc.devices().get(&c)?.symbol_links.iter().position(|l| l.symbols.contains(&r))
}

/// Link `symbols` (the leading one first): the device and one `ModifyDevice`, none when every symbol is already in the
/// leading symbol's group.
///
/// # Errors
/// Fewer than two symbols, one named twice, more than [`MAX_LINKED`] in the group; a symbol that is not there or not a
/// device's; symbols of two devices or on two pages; a symbol already in another group.
pub fn plan_link(doc: &Document, symbols: &[RepresentationId]) -> Result<(DeviceId, Vec<Op>), CmdError> {
    let Some(first) = symbols.first().copied() else {
        return Err(CmdError::input("`symbols` names the leading symbol first, then the symbols it links."));
    };
    if symbols.len() < 2 {
        return Err(CmdError::refused("Link at least two symbols: the leading one, then the others."));
    }
    let (c, page) = symbol_of(doc, first)?;
    for r in &symbols[1..] {
        let (d, p) = symbol_of(doc, *r)?;
        if d != c {
            return Err(CmdError::refused(format!(
                "Linked symbols belong to one device: the first is {}'s, another is {}'s.",
                tag_words(doc, c),
                tag_words(doc, d)
            )));
        }
        if p != page {
            return Err(CmdError::refused("Linked symbols are on one page."));
        }
    }
    let device = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let mut links = device.symbol_links.clone();
    let at = group_of(doc, c, first);
    let mut group = at.map_or_else(|| SymbolLink { symbols: vec![first] }, |i| links[i].clone());
    if symbols.iter().collect::<std::collections::BTreeSet<_>>().len() != symbols.len() {
        return Err(CmdError::refused("A symbol is named twice."));
    }
    for r in &symbols[1..] {
        if group.symbols.contains(r) {
            continue;
        }
        if group_of(doc, c, *r).is_some() {
            return Err(CmdError::refused(format!("That symbol {ALREADY}.")));
        }
        group.symbols.push(*r);
    }
    if group.symbols.len() > MAX_LINKED {
        return Err(CmdError::refused(format!("A link joins at most {MAX_LINKED} symbols.")));
    }
    match at {
        Some(i) if links[i] == group => return Ok((c, Vec::new())),
        Some(i) => links[i] = group,
        None => links.push(group),
    }
    let after = ecad_model::Device { symbol_links: links, ..device.clone() };
    Ok((c, vec![Op::ModifyDevice { id: c, before: device.clone(), after }]))
}

/// Remove the group that holds symbol `r`: the device and one `ModifyDevice`.
///
/// # Errors
/// A symbol that is not there, not a device's, or in no group.
pub fn plan_unlink(doc: &Document, r: RepresentationId) -> Result<(DeviceId, Vec<Op>), CmdError> {
    let (c, _) = symbol_of(doc, r)?;
    let i = group_of(doc, c, r).ok_or_else(|| CmdError::refused("That symbol is not linked."))?;
    let device = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let mut after = device.clone();
    after.symbol_links.remove(i);
    Ok((c, vec![Op::ModifyDevice { id: c, before: device.clone(), after }]))
}

/// Refusal of a pick or a change made on a symbol link's line alone.
pub const LINK_DERIVED: &str = "A symbol link's line is drawn from its symbols: move the symbols, or erase the line to unlink them.";

/// The hover line of a symbol link's line.
pub fn hover(doc: &Document, c: DeviceId) -> String {
    format!("{} mechanical link (erase the line to unlink)", tag_words(doc, c))
}

/// The ops removing groups `(device, index)`, one `ModifyDevice` per device: erasing a link's line unlinks it.
pub fn unlink_groups(doc: &Document, groups: &std::collections::BTreeSet<(DeviceId, u32)>) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut devices: Vec<DeviceId> = groups.iter().map(|(c, _)| *c).collect();
    devices.dedup();
    for c in devices {
        let Some(device) = doc.devices().get(&c) else { continue };
        let mut after = device.clone();
        let mut i = 0u32;
        after.symbol_links.retain(|_| {
            let keep = !groups.contains(&(c, i));
            i += 1;
            keep
        });
        if after.symbol_links.len() != device.symbol_links.len() {
            ops.push(Op::ModifyDevice { id: c, before: device.clone(), after });
        }
    }
    ops
}

/// Whether symbol `r` of device `c` is linked and not the leader: its tag is hidden.
pub fn follows(doc: &Document, c: DeviceId, r: RepresentationId) -> bool {
    doc.devices().get(&c).is_some_and(|d| d.symbol_links.iter().any(|l| l.follows(r)))
}

// ---------------------------------------------------------------------------------------------
// The line

/// One dash of a symbol link's line on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkDash {
    pub device: DeviceId,
    /// The group's index on the device.
    pub group: u32,
    pub a: Pt,
    pub b: Pt,
}

/// The dash and gap of a mechanical link, as the built-in symbols draw theirs (`library/README.md`).
const DASH: f64 = 1.5;
const GAP: f64 = 1.0;
/// Most dashes one link draws.
const MAX_DASHES: usize = 2_000;

/// Every dash of the symbol links drawn on `page`.
pub fn parts_on_page(doc: &Document, page: PageId) -> Vec<LinkDash> {
    let mut out = Vec::new();
    for (c, d) in doc.devices().iter().filter(|(_, d)| !d.symbol_links.is_empty()) {
        for (g, l) in (0u32..).zip(&d.symbol_links) {
            let boxes: Vec<Option<(Pt, Pt)>> = l.symbols.iter().map(|r| symbol_box(doc, *r, page)).collect();
            for pair in boxes.windows(2) {
                if let [Some(a), Some(b)] = pair {
                    for (p, q) in path(*a, *b).windows(2).map(|w| (w[0], w[1])) {
                        for (a, b) in dashes(p, q) {
                            if out.len() >= MAX_DASHES {
                                return out;
                            }
                            out.push(LinkDash { device: *c, group: g, a, b });
                        }
                    }
                }
            }
        }
    }
    out
}

/// Symbol `r`'s box on `page`, when it is drawn there.
fn symbol_box(doc: &Document, r: RepresentationId, page: PageId) -> Option<(Pt, Pt)> {
    let rep = doc.representations().get(&r).filter(|x| x.page == page)?;
    let (def, pl) = crate::devices::tags::rep_definition(doc, rep)?;
    pl.is_valid().then(|| crate::devices::texts::placed_box(def, &pl)).flatten()
}

/// The line from box `a` to box `b`: from `a`'s edge into `b` as far as its middle (where a contact's blade crosses),
/// straight across where their spans overlap, else one elbow (out of `a`'s side at its middle, then up or down onto
/// `b`'s edge).
fn path((alo, ahi): (Pt, Pt), (blo, bhi): (Pt, Pt)) -> Vec<Pt> {
    let mid = |lo: f64, hi: f64| f64::midpoint(lo, hi);
    let (ylo, yhi) = (alo.y.max(blo.y), ahi.y.min(bhi.y));
    let (xlo, xhi) = (alo.x.max(blo.x), ahi.x.min(bhi.x));
    // Side by side: across at the middle of the rows they share.
    if ylo <= yhi && (ahi.x < blo.x || bhi.x < alo.x) {
        let y = mid(ylo, yhi);
        let bx = mid(blo.x, bhi.x);
        return if ahi.x < blo.x { vec![Pt::new(ahi.x, y), Pt::new(bx, y)] } else { vec![Pt::new(alo.x, y), Pt::new(bx, y)] };
    }
    // One above the other: up or down at the middle of the columns they share.
    if xlo <= xhi && (ahi.y < blo.y || bhi.y < alo.y) {
        let x = mid(xlo, xhi);
        let by = mid(blo.y, bhi.y);
        return if ahi.y < blo.y { vec![Pt::new(x, ahi.y), Pt::new(x, by)] } else { vec![Pt::new(x, alo.y), Pt::new(x, by)] };
    }
    // Offset both ways (or overlapping): one elbow.
    let y = mid(alo.y, ahi.y);
    let x = mid(blo.x, bhi.x);
    let from = if blo.x > ahi.x { Pt::new(ahi.x, y) } else { Pt::new(alo.x, y) };
    let to = if blo.y > y { Pt::new(x, blo.y) } else { Pt::new(x, bhi.y) };
    vec![from, Pt::new(x, y), to]
}

/// The dashes from `p` to `q`.
fn dashes(p: Pt, q: Pt) -> Vec<(Pt, Pt)> {
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let len = dx.hypot(dy);
    if !len.is_finite() || len <= 0.0 {
        return Vec::new();
    }
    let at = |s: f64| Pt::new(p.x + dx * s / len, p.y + dy * s / len);
    let mut out = Vec::new();
    let mut s = 0.0;
    while s < len && out.len() < MAX_DASHES {
        out.push((at(s), at((s + DASH).min(len))));
        s += DASH + GAP;
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// Joins symbols of one device with a mechanical link (a dashed line), as the two contacts of an E-stop: the first
/// symbol leads and keeps the tag, the others' tags are hidden. The symbols are on one page. When the first symbol is
/// already linked, the others join its link.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinksymbolsParams {
    /// The symbols (representation IDs), the leading one first.
    pub symbols: Vec<RepresentationId>,
}

/// What `linksymbols` did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LinksymbolsReply {
    /// The device whose symbols are linked.
    pub device: DeviceId,
    /// Its tag (or `(no tag)`).
    pub tag: String,
    /// How many symbols the link joins now.
    pub linked: usize,
    /// Whether anything changed.
    pub changed: bool,
}
impl Reply for LinksymbolsReply {}

/// `linksymbols`: a mechanical link between symbols of one device.
pub enum Linksymbols {}
impl Request for Linksymbols {
    const ID: &'static str = "linksymbols";
    type Params = LinksymbolsParams;
    type Reply = LinksymbolsReply;
}

impl Generic for Linksymbols {
    const TITLE: &'static str = "Link Symbols";

    fn run(p: LinksymbolsParams, cx: &mut Cx<'_>) -> Result<Outcome<LinksymbolsReply>, CmdError> {
        let (c, ops) = plan_link(cx.doc, &p.symbols)?;
        let changed = !ops.is_empty();
        let linked = match ops.first() {
            Some(Op::ModifyDevice { after, .. }) => {
                after.symbol_links.iter().find(|l| l.symbols.contains(&p.symbols[0])).map_or(0, |l| l.symbols.len())
            }
            _ => group_of(cx.doc, c, p.symbols[0]).and_then(|i| cx.doc.devices().get(&c).map(|d| d.symbol_links[i].symbols.len())).unwrap_or(0),
        };
        let tag = tag_words(cx.doc, c);
        let label = format!("Link symbols of {tag}");
        Ok(Outcome::edit_if_any(label, ops, LinksymbolsReply { device: c, tag, linked, changed }))
    }
}

/// Removes the mechanical link a symbol is in: every symbol of that link shows its tag again.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnlinksymbolsParams {
    /// Any symbol of the link (a representation ID).
    pub representation: RepresentationId,
}

/// What `unlinksymbols` did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct UnlinksymbolsReply {
    /// The device whose link went.
    pub device: DeviceId,
    /// How many symbols it joined.
    pub unlinked: usize,
}
impl Reply for UnlinksymbolsReply {}

/// `unlinksymbols`: remove a mechanical link between symbols of one device.
pub enum Unlinksymbols {}
impl Request for Unlinksymbols {
    const ID: &'static str = "unlinksymbols";
    type Params = UnlinksymbolsParams;
    type Reply = UnlinksymbolsReply;
}

impl Generic for Unlinksymbols {
    const TITLE: &'static str = "Unlink Symbols";

    fn run(p: UnlinksymbolsParams, cx: &mut Cx<'_>) -> Result<Outcome<UnlinksymbolsReply>, CmdError> {
        let (c, ops) = plan_unlink(cx.doc, p.representation)?;
        let unlinked =
            group_of(cx.doc, c, p.representation).and_then(|i| cx.doc.devices().get(&c).map(|d| d.symbol_links[i].symbols.len())).unwrap_or(0);
        let label = format!("Unlink symbols of {}", tag_words(cx.doc, c));
        Ok(Outcome::edit(label, ops, UnlinksymbolsReply { device: c, unlinked }))
    }
}
