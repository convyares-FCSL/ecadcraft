//! The wire commands' rules: nets and their
//! numbers, potentials and wire types, the wiring settings, joins and the wire itself.
//! Each function reads the document and returns the ops to commit and what to report.

use ecad_model::geometry::units::Radians;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wiring::{self, Scheme};
use ecad_model::geometry::colour::ColourWords;
use ecad_model::{
    ConnectionPointId, Document, End, IdAllocator, NetData, NetKey, Noun, ObjectRef, Op, PageId, Placement, ProjectSettings, Pt, RouteEnd, RouteId,
    Style, StyleRef, Wire, WireId,
};

use super::nets::{self, NetFollowed, NetPage, NetPoint, NetReply, PotentialSetting, WireTypeName, WiresettingsReply};
use super::order::WireRun;
use crate::error::{CmdError, msg};
use crate::wires;

/// `nets` lists at most this many by default.
pub const DEFAULT_LIMIT: usize = 200;
/// …and at most this many per call.
pub const MAX_LIMIT: usize = 2000;
/// Most rows in the potentials table.
pub(crate) const MAX_POTENTIALS: usize = 200;

/// Which net a command means: by one of its wires, one of its connection points, or its number
/// (the first such net, in listing order). The first given wins, in that order.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct NetChoice {
    pub conductor: Option<WireId>,
    pub connection_point: Option<ConnectionPointId>,
    pub number: Option<String>,
}

impl NetChoice {
    /// Whether any of the three is given.
    pub(crate) fn is_given(&self) -> bool {
        self.conductor.is_some() || self.connection_point.is_some() || self.number.is_some()
    }
}

/// The net `net` as shown.
pub(crate) fn net_view(doc: &Document, net: &NetData) -> NetReply {
    let pot = wiring::net_potential(doc, net);
    let order: BTreeMap<PageId, usize> = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i + 1)).collect();
    let mut pages: BTreeMap<usize, NetPage> = BTreeMap::new();
    for c in &net.wires {
        for r in wires::routes::routes_of_wire(doc, *c).into_iter().filter_map(|r| doc.routes().get(&r)) {
            let Some(n) = order.get(&r.page) else { continue };
            let col = r.points.first().and_then(|a| wiring::place(doc, r.page, *a)).map(|p| p.column_label);
            let slot = pages.entry(*n).or_insert_with(|| NetPage { page: ecad_model::document::book::page_number(doc, r.page), column: None });
            if slot.column.is_none() {
                slot.column = col;
            }
        }
    }
    let points = net
        .connection_points
        .iter()
        .filter(|t| doc.connection_points().get(t).is_none_or(|x| x.owner.aid().is_none()))
        .map(|t| NetPoint { connection_point: *t, label: wires::words::point_words(doc, *t) })
        .collect();
    let continuations = net
        .connection_points
        .iter()
        .filter_map(|t| doc.connection_points().get(t))
        .filter_map(|x| x.owner.aid())
        .filter_map(|a| crate::continuations::continuation(doc, a).map(|_| crate::continuations::display_name(doc, a)))
        .collect();
    let draws = crate::styles::wire::WireDraws::new(doc);
    let found: BTreeSet<StyleRef> = net.wires.iter().filter_map(|c| draws.wire_type(doc, *c).0).collect();
    let named = |id: &StyleRef| WireTypeName { id: id.text(), name: ecad_model::registry::styles::name(doc, &crate::styles::wire::CATALOGUE, id) };
    let untyped = net.wires.iter().any(|c| draws.wire_type(doc, *c).0.is_none());
    let (wire_type, wire_types) = match (found.len(), untyped) {
        (1, false) => (found.first().map(named), None),
        (0, _) => (None, None),
        _ => (None, Some(found.iter().map(named).collect())),
    };
    NetReply {
        number: wiring::net_number(doc, net),
        fixed: wiring::net_fixed(net),
        potential: pot.name,
        wire_type,
        wire_types,
        wires: net.wires.iter().copied().collect(),
        points,
        continuations,
        pages: pages.into_values().collect(),
        runs: {
            let nets: BTreeSet<_> = net.wires.iter().filter_map(|w| doc.wires().get(w)).map(|w| w.net).collect();
            nets.into_iter().map(|n| WireRun::of(doc, n)).collect()
        },
    }
}

/// A net's sort key in listings: its first conductor, else its first terminal.
fn sort_key(net: &NetData) -> (u8, u128) {
    match net.first_conductor() {
        Some(c) => (0, c.0),
        None => (1, net.connection_points.first().map_or(0, |t| t.0)),
    }
}

/// The net `choice` names.
///
/// # Errors
/// No such wire or connection point, no net with that number, or nothing given.
pub(crate) fn chosen_net(doc: &Document, choice: &NetChoice) -> Result<NetKey, CmdError> {
    let conn = doc.connectivity();
    if let Some(c) = choice.conductor {
        return conn.net_of_conductor(c).ok_or(CmdError::NotFound(Noun::Wire));
    }
    if let Some(t) = choice.connection_point {
        return conn.net_of_connection_point(t).ok_or(CmdError::NotFound(Noun::ConnectionPoint));
    }
    if let Some(n) = &choice.number {
        let n = n.trim();
        let mut nets: Vec<NetKey> = conn.nets_numbered(n).map(|(id, _)| id).collect();
        nets.sort_by_key(|id| conn.net(*id).map(sort_key));
        return nets.first().copied().ok_or_else(|| CmdError::not_found("wire", format!("no net has number {n}")));
    }
    Err(CmdError::input("one of `wire`, `connection_point` or `number` is required"))
}

/// The net `choice` names, as shown (`net`).
///
/// # Errors
/// As [`chosen_net`].
pub(crate) fn net(doc: &Document, choice: &NetChoice) -> Result<NetReply, CmdError> {
    let id = chosen_net(doc, choice)?;
    let net = doc.connectivity().net(id).ok_or(CmdError::NotFound(Noun::Net))?;
    Ok(net_view(doc, net))
}

/// What `nets` lists.
#[derive(Debug, Clone, Default)]
pub(crate) struct NetsQuery {
    /// Only nets drawn on this page.
    pub page: Option<PageId>,
    /// One net (or, by number, every net with that number).
    pub choice: NetChoice,
    /// Also nets without a wire.
    pub all: bool,
    /// At most this many (1 to [`MAX_LIMIT`]).
    pub limit: usize,
    /// The cursor `next` gave.
    pub after: Option<String>,
}

/// One page of `nets`.
#[derive(Debug, Clone)]
pub(crate) struct NetsPage {
    pub nets: Vec<NetReply>,
    /// The cursor for the next page, when there is more.
    pub next: Option<String>,
}

/// The nets `q` asks for, in listing order.
///
/// # Errors
/// As [`chosen_net`]; a page that does not exist; an unreadable cursor.
pub(crate) fn nets(doc: &Document, q: &NetsQuery) -> Result<NetsPage, CmdError> {
    let conn = doc.connectivity();
    let mut ids: Vec<NetKey> = if q.choice.is_given() {
        if let Some(n) = &q.choice.number { conn.nets_numbered(n.trim()).map(|(id, _)| id).collect() } else { vec![chosen_net(doc, &q.choice)?] }
    } else if let Some(pg) = q.page {
        if !doc.pages().contains_key(&pg) {
            return Err(CmdError::not_found("page", format!("page {pg} does not exist")));
        }
        let mut set = BTreeSet::new();
        for r in doc.routes_on(pg) {
            if let Some(id) = wires::routes::wire_of_route(doc, r).and_then(|c| conn.net_of_conductor(c)) {
                set.insert(id);
            }
        }
        set.into_iter().collect()
    } else {
        conn.nets().map(|(id, _)| id).collect()
    };
    ids.retain(|id| conn.net(*id).is_some_and(|n| q.all || !n.wires.is_empty()));
    let mut keyed: Vec<((u8, u128), NetKey)> = ids.into_iter().filter_map(|id| conn.net(id).map(|n| (sort_key(n), id))).collect();
    keyed.sort();
    if let Some(a) = &q.after {
        let cursor = ecad_model::hex_id(a).ok_or_else(|| CmdError::input("`after` must be a cursor from `next`"))?;
        keyed.retain(|((_, k), _)| *k > cursor);
    }
    let more = keyed.len() > q.limit;
    let shown: Vec<_> = keyed.into_iter().take(q.limit).collect();
    let next = more.then(|| shown.last().map(|((_, k), _)| format!("{k:032x}"))).flatten();
    let nets = shown.iter().filter_map(|(_, id)| conn.net(*id)).map(|n| net_view(doc, n)).collect();
    Ok(NetsPage { nets, next })
}

/// A net in words for refusals: its first device point and page (`-K01:A1, /2.1`).
fn where_words(doc: &Document, net: &NetData) -> String {
    let point = wires::words::net_points(doc, net).into_iter().next();
    let place = net.first_conductor().and_then(|c| {
        wires::routes::routes_of_wire(doc, c).into_iter().filter_map(|r| doc.routes().get(&r)).find_map(|r| {
            let a = *r.points.first()?;
            Some(wiring::place(doc, r.page, a)?.text(doc.settings().reference_style()))
        })
    });
    [point, place].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// The next free number in the scope of `value` (its prefix), with its padding; this net's own
/// next free number when `value` has no sequence.
fn next_like(doc: &Document, value: &str, net: &NetData) -> String {
    match wiring::sequence_of(value) {
        Some((prefix, _)) => {
            let digits = value.len().saturating_sub(prefix.len());
            let n = doc.connectivity().next_in(prefix);
            format!("{prefix}{n:0digits$}")
        }
        None => {
            let pot = wiring::net_potential(doc, net);
            wiring::Allocator::default().next(doc, net, &pot)
        }
    }
}

/// Why two nets cannot be merged; its text completes "The nets can't be merged: …".
#[derive(Debug)]
enum Unmergeable {
    /// They carry these two different potentials.
    Potentials(String, String),
    /// They are of one net already, whose wires have a number each.
    OneNet,
    /// Both have fixed numbers of their own.
    BothFixed,
    /// This net has no free wire end to land a continuation arrow on: its wires all run between two connection
    /// points.
    NoOpenEnd(String),
}

impl std::fmt::Display for Unmergeable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unmergeable::Potentials(x, y) => write!(f, "they carry different potentials ({x} and {y}), so joining them would short them"),
            Unmergeable::OneNet => f.write_str("they are joined already"),
            Unmergeable::BothFixed => f.write_str("both nets have fixed numbers of their own"),
            Unmergeable::NoOpenEnd(at) => {
                write!(f, "the net at {at} has no free wire end to land a reference arrow on (all its wires run between two connection points)")
            }
        }
    }
}

/// Whether merging nets `a` and `b` is electrically sensible: `Err` with the reason when not.
fn merge_sense(doc: &Document, a: &NetData, b: &NetData) -> Result<(), Unmergeable> {
    let (pa, pb) = (wiring::net_potential(doc, a), wiring::net_potential(doc, b));
    if let (Some(x), Some(y)) = (&pa.name, &pb.name)
        && !x.eq_ignore_ascii_case(y)
    {
        return Err(Unmergeable::Potentials(x.clone(), y.clone()));
    }
    let fixed: BTreeSet<&String> = a.fixed.keys().chain(b.fixed.keys()).collect();
    if fixed.len() > 1 {
        return Err(Unmergeable::BothFixed);
    }
    for net in [a, b] {
        if open_end(doc, net).is_none() {
            return Err(Unmergeable::NoOpenEnd(where_words(doc, net)));
        }
    }
    Ok(())
}

/// The free route end of a net to continue from: (route, end, page, point, direction away).
fn open_end(doc: &Document, net: &NetData) -> Option<(RouteId, End, PageId, Pt, Pt)> {
    for c in &net.wires {
        for r in wires::routes::routes_of_wire(doc, *c) {
            let Some(route) = doc.routes().get(&r) else { continue };
            let v = &route.points;
            for (end, e) in End::BOTH.into_iter().zip(route.ends) {
                if e != RouteEnd::Free {
                    continue;
                }
                let (at, prev) = if end == End::A { (v.first(), v.get(1)) } else { (v.last(), v.iter().rev().nth(1)) };
                let (Some(at), Some(prev)) = (at, prev) else { continue };
                let d = Pt::new(at.x - prev.x, at.y - prev.y);
                return Some((r, end, route.page, *at, d));
            }
        }
    }
    None
}

/// The rotation that points a continuation's arrow along `d` (snapped to 90°).
pub(crate) fn arrow_rotation(d: Pt) -> Radians {
    // The arrow runs to local (0, −5): rotation θ maps it to (sin θ, −cos θ).
    let theta = d.x.atan2(-d.y);
    let q = std::f64::consts::FRAC_PI_2;
    Radians((theta / q).round() * q)
}

/// The number the net `choice` names has now, to fix it as it is (the Properties panel's Fixed
/// box).
///
/// # Errors
/// As [`chosen_net`]; a net with no number yet.
pub(crate) fn current_number(doc: &Document, choice: &NetChoice) -> Result<String, CmdError> {
    let (_, net) = numbered_together(doc, choice)?;
    wiring::net_number(doc, &net).ok_or(CmdError::refused(msg::NO_NUMBER_TO_FIX))
}

/// The wires a number given to `choice` is for, which show one number by the project's rule, and their net: the whole net, or a
/// wire alone where each has its own. A net named by a point is taken whole.
///
/// # Errors
/// As [`chosen_net`].
fn numbered_together(doc: &Document, choice: &NetChoice) -> Result<(NetKey, NetData), CmdError> {
    let id = chosen_net(doc, choice)?;
    let net = doc.connectivity().net(id).ok_or(CmdError::NotFound(Noun::Net))?;
    let shows = |u: &NetData, n: &String| wiring::net_number(doc, u).as_deref() == Some(n.trim());
    let of = match (choice.conductor, &choice.number) {
        (Some(c), _) => wiring::unit_with(doc, net, c),
        (None, Some(n)) if choice.connection_point.is_none() => wiring::units(doc, net).into_iter().find(|u| shows(u, n)),
        _ => wiring::seen(doc, net),
    };
    Ok((id, of.map_or_else(|| net.clone(), std::borrow::Cow::into_owned)))
}

/// How many wires show one number with the wires `of` by the project's rule, they among them; `None` where `of` show more
/// than one, so that one typed for the first is not for all of them.
pub fn number_shared_by(doc: &Document, of: &[WireId]) -> Option<usize> {
    let conn = doc.connectivity();
    let first = *of.first()?;
    let unit = wiring::unit_with(doc, conn.net(conn.net_of_conductor(first)?)?, first)?;
    of.iter().all(|w| unit.wires.contains(w)).then_some(unit.wires.len())
}

/// What to do when another net uses the number `wirenumber` was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    /// The other net takes this one's number.
    Swap,
    /// This net takes the next free number instead.
    Another,
    /// The nets are joined with a continuation pair named for the number.
    Merge,
}

/// What `wirenumber` did.
#[derive(Debug, Clone)]
pub enum Numbered {
    /// The fixed number released (`ops` empty: it was not fixed).
    Released { ops: Vec<Op>, number: String, conductors: usize },
    /// The number fixed (`ops` empty: it already was).
    Fixed { ops: Vec<Op>, number: String, conductors: usize },
    /// The number was taken, and the net took the next free one instead.
    Another { ops: Vec<Op>, number: String, conductors: usize },
    /// The number was taken, and the other net took this one's.
    Swapped { ops: Vec<Op>, number: String, conductors: usize, swapped: String },
    /// The number was taken, and the nets were joined with a continuation pair.
    Merged { ops: Vec<Op>, number: String, continuations: Vec<ecad_model::AidId> },
}

impl Numbered {
    /// The ops, and the history label for them.
    pub fn ops(&self) -> (&[Op], &'static str) {
        match self {
            Numbered::Released { ops, .. } => (ops, "Release wire number"),
            Numbered::Fixed { ops, .. } | Numbered::Another { ops, .. } => (ops, "Fix wire number"),
            Numbered::Swapped { ops, .. } => (ops, "Swap wire numbers"),
            Numbered::Merged { ops, .. } => (ops, "Merge nets"),
        }
    }
}

/// `wirenumber`: fix the number `value` on the net `choice` names (`None`: release its fixed
/// number). A number another net uses needs `conflict`: `swap`, `another` or `merge`.
///
/// # Errors
/// As [`chosen_net`]; a net with no wire; a taken number without `conflict`; a merge that is not sensible or has nowhere to continue from.
pub(crate) fn wirenumber(
    doc: &Document, ids: &mut IdAllocator, style: Style, choice: &NetChoice, value: Option<&str>, conflict: Option<Conflict>,
) -> Result<Numbered, CmdError> {
    let (id, net) = numbered_together(doc, choice)?;
    if net.wires.is_empty() {
        return Err(CmdError::refused("That net has no wire to number."));
    }
    let conductors = net.wires.len();
    let Some(v) = value else {
        let number = wiring::net_number(doc, &net).ok_or(CmdError::refused("That net has no number to release."))?;
        let ops = wiring::write_ops(doc, &net, &number, false);
        return Ok(Numbered::Released { ops, number, conductors });
    };
    let v = v.to_string();
    let conn = doc.connectivity();
    let exempt = doc.settings().wiring.potentials.iter().any(|x| !x.numbered && x.prefix.as_deref() == Some(v.as_str()));
    // The rest of its own net counts where the project gives it another number.
    let rest = || {
        let own = conn.net(id).into_iter().flat_map(|n| wiring::units(doc, n));
        own.filter(|u| u.wires.is_disjoint(&net.wires) && wiring::net_number(doc, u).as_deref() == Some(v.as_str())).map(|u| (id, u.into_owned()))
    };
    let shown =
        |n: &NetData| wiring::units(doc, n).into_iter().find(|u| u.numbers.contains_key(&v)).map_or_else(|| n.clone(), std::borrow::Cow::into_owned);
    let elsewhere = || conn.nets_numbered(&v).filter(|(n, _)| *n != id).filter_map(|(n, _)| Some((n, shown(conn.net(n)?))));
    let others: Vec<(NetKey, NetData)> = if exempt { Vec::new() } else { rest().chain(elsewhere()).collect() };
    let Some((other_id, other)) = others.first().cloned() else {
        let ops = wiring::write_ops(doc, &net, &v, true);
        return Ok(Numbered::Fixed { ops, number: v, conductors });
    };
    let next = next_like(doc, &v, &net);
    let sense = if other_id == id { Err(Unmergeable::OneNet) } else { merge_sense(doc, &net, &other) };
    match conflict {
        None => {
            let merge = match &sense {
                Ok(()) => "\"merge\" (join the two nets with a reference pair named for it)".to_string(),
                Err(why) => format!("not \"merge\": {why}"),
            };
            let swap = match wiring::net_number(doc, &net) {
                Some(mine) => format!("\"swap\" (that net takes {mine})"),
                None => format!("\"swap\" (that net takes {next})"),
            };
            let by = where_words(doc, &other);
            let said =
                format!("{v} is used by another net ({by}). Choose: {swap}, \"another\" ({next}, the next free), or {merge}; give it as `conflict`.");
            Err(CmdError::in_use(by, said))
        }
        Some(Conflict::Another) => Ok(Numbered::Another { ops: wiring::write_ops(doc, &net, &next, true), number: next, conductors }),
        Some(Conflict::Swap) => {
            if others.len() > 1 {
                return Err(CmdError::in_use(
                    format!("{} other nets", others.len()),
                    format!("{v} is used by {} other nets; choose another number.", others.len()),
                ));
            }
            let theirs = wiring::net_number(doc, &net).unwrap_or_else(|| next.clone());
            let mut ops = wiring::write_ops(doc, &net, &v, true);
            ops.extend(wiring::write_ops(doc, &other, &theirs, wiring::net_fixed(&other)));
            Ok(Numbered::Swapped { ops, number: v, conductors, swapped: theirs })
        }
        Some(Conflict::Merge) => {
            sense.map_err(|why| CmdError::refused(format!("The nets can't be merged: {why}.")))?;
            let name = wires::valid_name(&v)
                .map_err(|_| CmdError::refused(format!("The nets can't be merged: {v} is not a reference name ({}).", wires::NAME_RULE)))?;
            let symbol = crate::continuations::arrow_symbol(doc, crate::continuations::PROJECT_CHOICE)?;
            let mut ops = wiring::write_ops(doc, &net, &v, true);
            let mut continuations = Vec::new();
            for n in [&net, &other] {
                let (_, _, page, at, d) = open_end(doc, n).ok_or_else(|| {
                    CmdError::refused(format!(
                        "The nets can't be merged: the net at {} has no free wire end to land a reference arrow on.",
                        where_words(doc, n)
                    ))
                })?;
                let aid = wires::continuation_aid(&name, None)?;
                let placement = Placement { origin: at, rotation: arrow_rotation(d), mirror: false, scale: crate::symbols::drawn_scale(doc) };
                // The plan lands the free route end at the point.
                let t = wires::placing::plan_tagless(doc, ids, page, style.clone(), symbol, placement, aid)?;
                continuations.push(t.aid);
                ops.extend(t.ops);
            }
            Ok(Numbered::Merged { ops, number: v, continuations })
        }
    }
}

/// `potential`: the ops giving the whole nets of the wires `named` the potential `value` (`None`: clear it), and every wire of
/// those nets (a wire in no net is a net of its own).
///
/// # Errors
/// No such wire.
pub fn potential(doc: &Document, named: &[WireId], value: Option<&str>) -> Result<(Vec<Op>, BTreeSet<WireId>), CmdError> {
    if !named.iter().all(|c| doc.wires().contains_key(c)) {
        return Err(CmdError::NotFound(Noun::Wire));
    }
    let conn = doc.connectivity();
    let nets: BTreeSet<NetKey> = named.iter().filter_map(|c| conn.net_of_conductor(*c)).collect();
    let mut wires: BTreeSet<WireId> = nets.into_iter().filter_map(|id| conn.net(id)).flat_map(|n| n.wires.iter().copied()).collect();
    wires.extend(named);
    // The row of that name (added here when new).
    let mut ops = Vec::new();
    let value = match value.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => {
            let (id, row) = super::potentials::potential_ref(doc, v)?;
            ops.extend(row);
            Some(id)
        }
        None => None,
    };
    for w in &wires {
        let Some(before) = doc.wires().get(w) else { continue };
        if before.potential != value {
            let after = Wire { potential: value, ..before.clone() };
            ops.push(Op::ModifyWire { id: *w, before: before.clone(), after });
        }
    }
    Ok((ops, wires))
}

/// The wires `ops` change beside those `named`, which follow since they are of the same nets; `None` when none does.
pub(crate) fn follow(doc: &Document, named: &[WireId], ops: &[Op]) -> Option<NetFollowed> {
    /// How many wires are named before the rest is counted.
    const NAMED: usize = 5;
    let changed = || ops.iter().filter_map(|o| if let Op::ModifyWire { id, .. } = o { Some(*id) } else { None });
    let named: BTreeSet<WireId> = named.iter().copied().collect();
    let wires: Vec<WireId> = changed().filter(|w| !named.contains(w)).collect();
    if wires.is_empty() {
        return None;
    }
    let mut words: Vec<String> = wires.iter().map(|w| wires::words::wire_with_ends(doc, *w)).collect();
    words.sort_by(|a, b| ecad_model::naming::order::natural_cmp(a, b));
    words.truncate(NAMED);
    let of_its_own = |w: &WireId| {
        doc.wires().get(w).is_some_and(|x| (x.wire_type.is_some() || x.colours.is_some() || x.size.is_some()) && !wiring::is_core(doc, *w))
    };
    Some(NetFollowed {
        wires: wires.len(),
        pages: wires.iter().flat_map(|w| wires::routes::wire_pages(doc, *w)).collect::<BTreeSet<_>>().len(),
        by_hand: changed().filter(of_its_own).count(),
        named: words,
    })
}

/// `potential {line}`: the ops giving line `r` the potential `value` (`None`: clear it): the net of the wire it
/// carries, or, for a line with a free end that carries none, the line's own until the wire it becomes takes it.
/// Returns the ops, how many wires changed hands and the wire it carries.
///
/// # Errors
/// No such line; the potential is not a valid text.
pub fn line_potential(doc: &Document, r: ecad_model::RouteId, value: Option<&str>) -> Result<(Vec<Op>, usize, Option<WireId>), CmdError> {
    let route = doc.routes().get(&r).ok_or(CmdError::NotFound(Noun::Wire))?;
    if let Some(w) = crate::wires::routes::wire_of_route(doc, r) {
        let (ops, wires) = potential(doc, &[w], value)?;
        return Ok((ops, wires.len(), Some(w)));
    }
    let mut ops = Vec::new();
    let value = match value.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => {
            let (id, row) = super::potentials::potential_ref(doc, v)?;
            ops.extend(row);
            Some(id)
        }
        None => None,
    };
    if route.potential == value {
        return Ok((Vec::new(), 0, None));
    }
    let after = ecad_model::Route { potential: value, ..route.clone() };
    ops.push(Op::ModifyRoute { id: r, before: route.clone(), after });
    Ok((ops, 0, None))
}

/// The number wire `c` shows ([`wiring::wire_number`]: its net's, or its own numbering per
/// conductor).
pub fn number_of(doc: &Document, c: WireId) -> Option<String> {
    wiring::wire_number(doc, c)
}

/// The ops giving `conductors` wire type `value` (`None`: clear their own).
///
/// # Errors
/// No such wire.
pub(crate) fn wire_type_ops(doc: &Document, conductors: &[WireId], value: Option<&StyleRef>) -> Result<Vec<Op>, CmdError> {
    let mut ops = Vec::new();
    for id in conductors {
        let before = doc.wires().get(id).ok_or(CmdError::NotFound(Noun::Wire))?;
        if before.wire_type.as_ref() != value {
            ops.push(Op::ModifyWire { id: *id, before: before.clone(), after: Wire { wire_type: value.cloned(), ..before.clone() } });
        }
    }
    Ok(ops)
}

/// The wires `wiretype` acts on.
#[derive(Debug, Clone, PartialEq)]
pub enum Wires {
    /// One wire.
    One(WireId),
    /// Every wire of the net this one belongs to.
    Net(WireId),
    /// These wires.
    Many(Vec<WireId>),
}

/// What `wiretype` did.
#[derive(Debug, Clone)]
pub(crate) struct TypedWires {
    pub ops: Vec<Op>,
    /// The history label.
    pub label: String,
    pub wires: usize,
    /// The wire type set (`None`: cleared).
    pub wire_type: Option<StyleRef>,
}

/// `wiretype`: the wires' own wire type `value` (an ID or a name, or `custom` for values of each wire's own;
/// `None` clears it).
///
/// # Errors
/// No such wire; no such wire type.
pub(crate) fn wire_type(doc: &Document, ids: &mut ecad_model::IdAllocator, wires: Wires, value: Option<&str>) -> Result<TypedWires, CmdError> {
    let conductors: Vec<WireId> = match wires {
        Wires::One(c) => vec![c],
        Wires::Net(c) => {
            let conn = doc.connectivity();
            conn.net_of_conductor(c).and_then(|id| conn.net(id)).map(|n| n.wires.iter().copied().collect()).ok_or(CmdError::NotFound(Noun::Wire))?
        }
        Wires::Many(v) => v,
    };
    if value.is_some_and(crate::styles::custom::is_word) {
        return custom(doc, ids, &conductors);
    }
    let id = match value {
        Some(v) => Some(crate::styles::find(doc, &crate::styles::wire::CATALOGUE, v)?),
        None => None,
    };
    let ops = wire_type_ops(doc, &conductors, id.as_ref())?;
    let label = match &id {
        Some(i) => format!("Wire type {}", ecad_model::registry::styles::name(doc, &crate::styles::wire::CATALOGUE, i)),
        None => "Clear wire type".into(),
    };
    Ok(TypedWires { ops, label, wires: conductors.len(), wire_type: id })
}

/// [`wire_type`] with `custom`: each wire that has no values of its own yet gets an empty record for them.
fn custom(doc: &Document, ids: &mut ecad_model::IdAllocator, wires: &[WireId]) -> Result<TypedWires, CmdError> {
    use crate::styles::custom::{On, make};
    let mut ops = Vec::new();
    let mut last = None;
    for w in wires {
        let before = doc.wires().get(w).ok_or(CmdError::NotFound(Noun::Wire))?;
        let id = On::Wire(*w).values(doc).unwrap_or_else(|| {
            let id = make(ids, ecad_model::objects::styles::StyleBody::Wire(Default::default()), &mut ops);
            ops.push(Op::ModifyWire { id: *w, before: before.clone(), after: Wire { wire_type: Some(id.clone()), ..before.clone() } });
            id
        });
        last = Some(id);
    }
    Ok(TypedWires { ops, label: format!("Wire type {}", ecad_model::registry::styles::CUSTOM), wires: wires.len(), wire_type: last })
}

/// One row of the potentials table as given: words not given are empty.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PotentialRow {
    pub name: String,
    pub prefix: String,
    /// `None`: numbered.
    pub numbered: Option<bool>,
    /// What feeds it; `None`: not known.
    pub supply: Option<ecad_model::connectivity::supply::Supply>,
    /// Its supply is the project's incoming one.
    pub follows_incoming: bool,
    /// Whether the checks on supplies and joins count it.
    pub checked: bool,
    /// Whether its name is drawn at its lines' open ends.
    pub name_at_ends: bool,
    /// What it is in a circuit; `None`: not known.
    pub kind: Option<wiring::PotentialKind>,
    /// The device typed as feeding it.
    pub fed_by: Option<ecad_model::DeviceId>,
    /// What its own supply is protected at.
    pub protected_at: Option<ecad_model::geometry::units::Amps>,
    /// The wire type, colour and size its wires take.
    pub wire_type: Option<ecad_model::StyleRef>,
    pub colours: Option<ecad_model::objects::wire::Colours>,
    pub smallest_size: Option<ecad_model::objects::wire::WireSize>,
    /// What it says of its lines over its wire type.
    pub look: ecad_model::objects::styles::wire::LineLook,
    /// The test pulse its nets carry.
    pub test_pulse: Option<ecad_model::objects::test_pulse::TestPulse>,
    /// What a person says of it; empty: nothing.
    pub description: String,
}

/// A change to the wiring settings: what is `None` stays.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WireSettingsChange {
    pub scheme: Option<Scheme>,
    pub digits: Option<u64>,
    pub colour_style: Option<ColourWords>,
    pub label_height: Option<f64>,
    pub label_rule: Option<wiring::LabelRule>,
    pub label_min_length: Option<f64>,
    /// What one wire number counts.
    pub number_by: Option<wiring::NumberBy>,
    /// The neutral and earth bond; `Some(None)` takes the mark away.
    pub neutral_earth_bond: Option<Option<ecad_model::ConnectionPointId>>,
    pub unclassified_prefix: Option<String>,
    /// The whole table.
    pub potentials: Option<Vec<PotentialRow>>,
}

/// `wiresettings`: the project settings with `change` applied, checked; `incoming` is the project's incoming supply.
///
/// # Errors
/// The first value out of range or unknown, in words.
pub(crate) fn wire_settings(
    before: &ProjectSettings, incoming: Option<ecad_model::connectivity::supply::Supply>, change: &WireSettingsChange,
) -> Result<ProjectSettings, CmdError> {
    let mut after = before.clone();
    let w = &mut after.wiring;
    if let Some(sc) = change.scheme {
        w.scheme = sc;
    }
    if let Some(d) = change.digits {
        let d = Some(d).filter(|d| (1..=u64::from(wiring::MAX_DIGITS)).contains(d)).ok_or(CmdError::input("`digits` must be 1 to 6"))?;
        w.digits = Some(d as u8);
    }
    if let Some(c) = change.colour_style {
        w.colour_style = Some(c);
    }
    if let Some(hv) = change.label_height {
        w.label_height =
            Some(Some(hv).filter(|x| wiring::LABEL_HEIGHTS.contains(x)).ok_or(CmdError::input("`label_height` must be 0.5 to 10 (millimetres)"))?);
    }
    // The label rule and the shortest labelled wire.
    if let Some(r) = change.label_rule {
        w.label_rule = Some(r);
    }
    if let Some(lv) = change.label_min_length {
        w.label_min_length =
            Some(Some(lv).filter(|x| wiring::LABEL_MIN_LENGTHS.contains(x)).ok_or(CmdError::input("Shortest labelled wire is 0 to 100 mm."))?);
    }
    if let Some(b) = change.number_by {
        w.number_by = b;
    }
    if let Some(b) = change.neutral_earth_bond {
        w.neutral_earth_bond = b;
    }
    if let Some(u) = &change.unclassified_prefix {
        w.unclassified_prefix = wiring::valid_value("prefix", Some(u)).map_err(|e| CmdError::refused(e.to_string()))?;
    }
    if let Some(table) = &change.potentials {
        if table.len() > MAX_POTENTIALS {
            return Err(CmdError::refused(format!("at most {MAX_POTENTIALS} potentials")));
        }
        let mut rows = Vec::new();
        let mut names = BTreeSet::new();
        for r in table {
            let name = wiring::valid_value("potential", Some(r.name.trim()))
                .map_err(|e| CmdError::refused(e.to_string()))?
                .ok_or(CmdError::input("every potential needs a `name`"))?;
            if !names.insert(name.to_uppercase()) {
                return Err(CmdError::refused(format!("potential {name} is listed twice")));
            }
            if let Some(problem) = r.supply.as_ref().and_then(|s| s.problem()) {
                return Err(CmdError::refused(format!("{name}: {problem}")));
            }
            let supply = if r.follows_incoming { wires::incoming::followed(&name, r.kind, r.supply, incoming)? } else { r.supply };
            if r.protected_at.is_some() && (r.follows_incoming || supply.is_none()) {
                return Err(CmdError::refused(if r.follows_incoming {
                    format!("{name} follows the incoming supply, and is protected at what that is. Give it a supply of its own first.")
                } else {
                    format!("{name} has no supply of its own: type it first, then what it is protected at.")
                }));
            }
            if r.test_pulse.is_some() && r.kind != Some(wiring::PotentialKind::Safety) {
                return Err(CmdError::refused(format!("{name} is no safety potential: only one of those has a test pulse.")));
            }
            if r.look.line_weight.is_some_and(|w| !crate::styles::wire::LINE_WEIGHTS.contains(&w.0)) {
                return Err(CmdError::refused(format!("{name}: a line weight is 0.13 to 2.11 mm.")));
            }
            // A row kept by name keeps its id; a new one takes one made from its name.
            let mut table = w.clone();
            table.potentials.extend(rows.iter().cloned());
            let id = before.wiring.potential(name.as_str()).map_or_else(|| table.new_potential_id(name.as_str()), |p| p.id);
            rows.push(wiring::PotentialDef {
                id,
                supply,
                follows_incoming: r.follows_incoming,
                checked: r.checked,
                name_at_ends: r.name_at_ends,
                kind: r.kind,
                fed_by: r.fed_by,
                protected_at: r.protected_at,
                wire_type: r.wire_type.clone(),
                colours: r.colours.clone(),
                smallest_size: r.smallest_size,
                look: r.look.clone(),
                test_pulse: r.test_pulse.clone(),
                description: Some(r.description.trim())
                    .filter(|d| !d.is_empty())
                    .map(wiring::PotentialText::new)
                    .transpose()
                    .map_err(|e| CmdError::refused(format!("{name}: that description is refused: {e}.")))?,
                prefix: wiring::valid_value("prefix", Some(r.prefix.trim())).map_err(|e| CmdError::refused(e.to_string()))?,
                numbered: r.numbered.unwrap_or(true),
                name,
            });
        }
        w.potentials = rows;
    }
    Ok(after)
}

/// `renumberwires`: the ops renumbering the wires `only` names, or every wire (`all`: also numbered ones; fixed numbers
/// never change), and how many nets they renumber.
pub fn renumber(doc: &Document, all: bool, only: Option<&BTreeSet<WireId>>) -> (Vec<Op>, usize) {
    let ops = wiring::renumber(doc, all, only);
    let n = nets_changed(doc, &ops);
    (ops, n)
}

/// How many nets the wires `ops` change are in.
fn nets_changed(doc: &Document, ops: &[Op]) -> usize {
    let nets: BTreeSet<NetKey> = ops
        .iter()
        .filter_map(|op| match op {
            Op::ModifyWire { id, .. } => doc.connectivity().net_of_conductor(*id),
            _ => None,
        })
        .collect();
    nets.len()
}

/// The wires with an end on page `page`: those a line drawn there meets at a connection point.
pub fn wires_on(doc: &Document, page: PageId) -> BTreeSet<WireId> {
    let ends = doc.routes_on(page).filter_map(|r| doc.routes().get(&r)).flat_map(|r| r.ends).filter_map(ecad_model::RouteEnd::point);
    let points: BTreeSet<_> = ends.collect();
    points.into_iter().flat_map(|t| doc.ends_at(t)).map(|(w, _)| w).collect()
}

/// The numbers the wires `only` names show (`None`: every wire's), each group of wires that shows one counted once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Numbers {
    /// Automatic ones that can be taken off ([`wiring::can_take_off`]).
    pub automatic: usize,
    /// Fixed by hand.
    pub fixed: usize,
}

/// See [`Numbers`].
pub fn numbers(doc: &Document, only: Option<&BTreeSet<WireId>>) -> Numbers {
    let mut n = Numbers::default();
    for u in wiring::units_of(doc, only).iter().filter(|u| wiring::can_take_off(doc, u)) {
        *(if wiring::net_fixed(u) { &mut n.fixed } else { &mut n.automatic }) += 1;
    }
    n
}

/// `renumberwires {take_off}`: the ops taking the numbers off, fixed ones too with `fixed`, and how many nets they change.
///
/// # Errors
/// The project numbers wires as they are drawn: each would take a number again at once.
pub(crate) fn take_off(doc: &Document, only: Option<&BTreeSet<WireId>>, fixed: bool) -> Result<(Vec<Op>, usize), CmdError> {
    if numbers_at_once(doc) {
        return Err(CmdError::refused(msg::NUMBERED_AT_ONCE));
    }
    let ops = wiring::take_off(doc, only, fixed);
    let n = nets_changed(doc, &ops);
    Ok((ops, n))
}

/// Whether a wire without a number takes one at once, as it is drawn.
pub fn numbers_at_once(doc: &Document) -> bool {
    wiring::Numbering::of(doc).auto && !ecad_model::naming::numbering::provisional_on(doc)
}

/// `fixwirenumbers`: the ops fixing the numbers the wires `only` show, or freeing them, and how many numbers change. A net
/// with two fixed numbers is left for the person to settle.
pub(crate) fn fix_numbers(doc: &Document, only: &BTreeSet<WireId>, fixed: bool) -> (Vec<Op>, usize) {
    let (mut ops, mut n) = (Vec::new(), 0);
    for u in wiring::units_of(doc, Some(only)).iter().filter(|u| u.fixed.len() < 2 && (fixed || wiring::net_fixed(u))) {
        let new = wiring::net_number(doc, u).map(|number| wiring::write_ops(doc, u, &number, fixed)).unwrap_or_default();
        n += usize::from(!new.is_empty());
        ops.extend(new);
    }
    (ops, n)
}

/// `renumberwires {clear_fixed}`: every number off, fixed ones too, then every wire numbered; the ops and how many
/// nets they change.
pub fn renumber_cleared(doc: &Document) -> (Vec<Op>, usize) {
    let ops = wiring::renumber_cleared(doc);
    let n = nets_changed(doc, &ops);
    (ops, n)
}

/// What `joinwires` did.
#[derive(Debug, Clone)]
pub enum Joined {
    /// Two free route ends became one route.
    Merged { ops: Vec<Op>, survivor: RouteId, removed: RouteId, at: Pt },
    /// Free route ends landed on route `route` (a T): on its middle, or on its free end where three
    /// or more ends meet.
    Tee { ops: Vec<Op>, route: RouteId, landed: usize, at: Pt },
}

/// `joinwires`: two free route ends that meet at `at` become
/// one route; free ends on a route's middle, or three or more ends, land on one route there (a
/// T). `quiet` ends are never joined.
///
/// # Errors
/// Nothing to join there; a join that is too long or not sensible.
pub fn join_wires(doc: &Document, page: PageId, at: Pt, quiet: &[Pt], max_points: usize) -> Result<Joined, CmdError> {
    let loose = wires::joining::joinable_ends_at(doc, page, at, quiet);
    let through = wires::joining::interior_route_at(doc, page, at);
    if let ([a, b], None) = (loose.as_slice(), through)
        && let Some(j) = wires::joining::plan_end_join(doc, *a, *b, max_points)?
    {
        let snapped = [a, b].into_iter().find(|(r, _)| *r == j.survivor).and_then(|(r, e)| wires::joining::end_point(doc, *r, *e)).unwrap_or(at);
        return Ok(Joined::Merged { ops: j.ops, survivor: j.survivor, removed: j.removed, at: snapped });
    }
    // The route the ends land on: the one under the point, else the first free end's.
    let (route, place, landing): (RouteId, Pt, Vec<(RouteId, End)>) = match (through, loose.split_first()) {
        (Some(on), Some(_)) => (on.route, on.at, loose.iter().copied().filter(|(r, _)| *r != on.route).collect()),
        (None, Some(((r, e), rest))) => {
            (*r, wires::joining::end_point(doc, *r, *e).unwrap_or(at), rest.iter().copied().filter(|(x, _)| x != r).collect())
        }
        (_, None) => return Err(CmdError::refused(msg::NO_ENDS_TO_JOIN)),
    };
    if landing.is_empty() {
        return Err(CmdError::refused(msg::NO_ENDS_TO_JOIN));
    }
    for (r, _) in &landing {
        wires::joining::join_sense(doc, route, *r)?;
    }
    let mut edits = wires::routes::RouteEdits::new(doc);
    for (r, e) in &landing {
        edits.set_end(*r, *e, RouteEnd::On { route, at: place });
    }
    Ok(Joined::Tee { ops: edits.ops(), route, landed: landing.len(), at: place })
}

/// The `setprop` rules for a conductor or a continuation: `Ok(Some(value))` to write
/// (checked), `Err` to refuse; `Ok(None)` when the key is not one of those.
///
/// # Errors
/// A wire number or potential (they belong to the whole net), a tool-made device's kind, or a
/// caption on a device (a continuation's is `setprop {aids}`).
pub(crate) fn setprop_rule(_doc: &Document, object: ObjectRef, key: &str, _value: Option<&str>) -> Result<Option<Option<String>>, CmdError> {
    match object {
        // A caption only on a continuation (`setprop {aid}`).
        ObjectRef::Device(_) if key == crate::continuations::CAPTION_KEY => {
            Err(CmdError::refused("Only reference arrows have a caption; that is a device."))
        }
        _ => Ok(None),
    }
}

/// The project's wiring settings as `wiresettings` shows them (the label rule as resolved).
pub(crate) fn settings(doc: &Document, registry: &ecad_model::registry::data::Registry) -> WiresettingsReply {
    let w = &doc.settings().wiring;
    let label_rule = wires::label_rule::label_rule_word(doc).parse().unwrap_or_default();
    WiresettingsReply {
        scheme: w.scheme.into(),
        number_pattern: doc
            .display()
            .get(ecad_model::connectivity::number_pattern::NUMBER_PATTERN_KEY)
            .map(ToString::to_string)
            .filter(|p| ecad_model::connectivity::number_pattern::NumberPattern::parse(p).is_some()),
        colour_style: w.colour_style(),
        label_height: crate::pages::commands::sheets::wire_label_height(doc, registry),
        label_rule,
        label_min_length: wires::label_rule::label_min_length(doc),
        digits: w.digits(),
        number_by: w.number_by,
        neutral_earth_bond: w.bond(doc).map(|t| wires::words::point_words(doc, t)),
        unclassified_prefix: w.unclassified_prefix.clone(),
        potentials: w
            .potentials
            .iter()
            .map(|p| PotentialSetting {
                name: p.name.clone(),
                prefix: p.prefix.clone(),
                numbered: p.numbered,
                supply: p.supply,
                follows_incoming: p.follows_incoming,
                checked: p.checked,
                name_at_ends: p.name_at_ends,
                kind: p.kind,
                protected_at: p.protected_at,
                wire_type: p.wire_type.as_ref().map(ecad_model::StyleRef::text),
                colour: p.colours.clone(),
                smallest_size: p.smallest_size,
                look: p.look.clone(),
                test_pulse: p.test_pulse.as_ref().map(|t| nets::PulseParam {
                    name: t.name.to_string(),
                    from: t.from.filter(|d| doc.devices().contains_key(d)).map(|d| crate::devices::tags::tag_words(doc, d)),
                }),
                description: p.description.clone(),
                fed_by: p.fed_by.filter(|d| doc.devices().contains_key(d)).map(|d| crate::devices::tags::tag_words(doc, d)),
            })
            .collect(),
        incoming: wires::incoming::setting(doc),
        rewired: Vec::new(),
    }
}

/// Whether `wire` joins ends that meet other wires when `join` is not given:
/// the registered default `wire.join`.
pub fn join_by_default(doc: &Document) -> bool {
    ecad_model::registry::resolve(doc, &crate::defaults::wires::WIRE_JOIN, ecad_model::registry::Scope::project()).flag()
}

/// What setting potential `potential` (`None`: cleared) did to a wire's number, in words, when it changed it from
/// `before` to `after`: an automatic number follows its potential's sequence. `None` when it did not change.
///
/// # Example
/// ```
/// use ecad_electrical::wires::commands::wires::renumber_words;
/// assert_eq!(
///     renumber_words(Some("02"), Some("24V-01"), Some("24V")).as_deref(),
///     Some("Wire 02 is now 24V-01: 24V wires are numbered in 24V's own sequence.")
/// );
/// assert_eq!(renumber_words(Some("11"), Some("11"), Some("24V")), None);
/// ```
pub fn renumber_words(before: Option<&str>, after: Option<&str>, potential: Option<&str>) -> Option<String> {
    let (b, a) = (before?, after?);
    if a == b {
        return None;
    }
    Some(match potential {
        Some(p) => format!("Wire {b} is now {a}: {p} wires are numbered in {p}'s own sequence."),
        None => format!("Wire {b} is now {a}: with no potential it is numbered in the plain sequence."),
    })
}
