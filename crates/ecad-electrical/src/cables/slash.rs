//! What a cable slash crosses, and the words used about cables.
//!
//! One function, [`crossings`], decides which conductors a straight slash takes. The JSON form of
//! `cableslash` and its interactive preview both use it, so what is previewed is what is committed. The slash then
//! remembers the cores it took; [`ShownSlash`] is how it is drawn from them.
//!
//! # Semantics
//! Only routes on the given page are tested (through the page's route index):
//! every segment of each route's drawing. A route stands for the wire it carries
//! ([`crate::wires::routes::wire_of_route`]); a route carrying no wire is not tested.
//! All tests use the project's tolerance.
//! - C1 to C3: the slash crosses the inside of a route segment, passes through a bend, or ends on
//!   the inside of a route: the conductor **counts**.
//! - C4: the slash meets a route only at the route's own end point: **touched**, not counted.
//! - C5: the slash runs along a route segment (collinear overlap): **touched**, not counted.
//! - C6: a conductor crossed more than once counts once, at its first crossing.
//! - C7: a Line or Polyline item that is not a conductor route and meets the slash is
//!   **ignored** and reported. Arcs, circles, text, points and symbols are not tested.
//!
//! A conductor with any C1 to C3 crossing counts, whatever else it touches. Counted conductors
//! are ordered by the distance from the slash's first point to their first crossing; equal
//! distances (within tolerance) by conductor ID.
//!
//! This module stores nothing and has no notion of cores or numbering: the order is the member
//! order and nothing else.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{CableId, CorePosition, Document, ItemId, ItemKind, PageId, Primitive, Pt, RepresentationId, RouteId, Subject, WireId};

/// Most wires one cable may hold (input-derived sizes are capped, never trusted).
pub const MAX_CABLE_MEMBERS: usize = 10_000;

/// A line the slash takes: the wire it carries, or the line itself while it has no wire yet (a
/// loose line).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// The route crossed.
    pub route: RouteId,
    /// Where a core on it sits: the wire the route carries, else the route.
    pub position: CorePosition,
    /// Its first crossing point on the slash.
    pub at: Pt,
    /// The distance from the slash's first point to `at`.
    pub along: f64,
}

impl Crossing {
    /// The wire crossed, when the line carries one.
    pub fn wire(&self) -> Option<WireId> {
        self.position.wire()
    }
}

/// What a slash crosses on one page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Crossings {
    /// Counted conductors, in crossing order.
    pub members: Vec<Crossing>,
    /// Lines and polylines that are not conductor routes, in crossing order, with where.
    pub ignored: Vec<(ItemId, Pt)>,
    /// Conductors met only at a route end or along a segment (C4, C5), in ID order.
    pub touched: Vec<WireId>,
}

/// How a slash meets one segment.
enum Hit {
    /// They meet at one point, `along` the slash from its first point.
    Point { at: Pt, along: f64 },
    /// They overlap along a stretch (collinear).
    Along { along: f64 },
}

fn cross(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    ax * by - ay * bx
}

/// The distance from `p` to the infinite line through `a` with direction `(dx, dy)` of length
/// `len` (> 0).
fn line_dist(p: Pt, a: Pt, dx: f64, dy: f64, len: f64) -> f64 {
    (cross(dx, dy, p.x - a.x, p.y - a.y) / len).abs()
}

/// How slash `s0 → s1` meets segment `a → b`, within `tol`.
fn hit(s0: Pt, s1: Pt, a: Pt, b: Pt, tol: f64) -> Option<Hit> {
    let (dx, dy) = (s1.x - s0.x, s1.y - s0.y);
    let len_s = dx.hypot(dy);
    if !(len_s.is_finite() && len_s > 0.0) {
        return None;
    }
    let along_of = |p: Pt| ((p.x - s0.x) * dx + (p.y - s0.y) * dy) / len_s;
    let (ex, ey) = (b.x - a.x, b.y - a.y);
    let len_e = ex.hypot(ey);
    if !len_e.is_finite() {
        return None;
    }
    // A segment of no length is a point.
    if len_e <= tol {
        let t = along_of(a);
        return (line_dist(a, s0, dx, dy, len_s) <= tol && t >= -tol && t <= len_s + tol).then(|| Hit::Point { at: a, along: t.clamp(0.0, len_s) });
    }
    // Collinear: both ends of the segment on the slash's line.
    if line_dist(a, s0, dx, dy, len_s) <= tol && line_dist(b, s0, dx, dy, len_s) <= tol {
        let (ta, tb) = (along_of(a), along_of(b));
        let (lo, hi) = (ta.min(tb), ta.max(tb));
        return (hi >= -tol && lo <= len_s + tol).then(|| Hit::Along { along: lo.clamp(0.0, len_s) });
    }
    let denom = cross(dx, dy, ex, ey);
    if !(denom.is_finite() && denom != 0.0) {
        return None;
    }
    let (wx, wy) = (a.x - s0.x, a.y - s0.y);
    let t = cross(wx, wy, ex, ey) / denom;
    let u = cross(wx, wy, dx, dy) / denom;
    let (ts, ue) = (t * len_s, u * len_e);
    if !(ts.is_finite() && ue.is_finite()) || ts < -tol || ts > len_s + tol || ue < -tol || ue > len_e + tol {
        return None;
    }
    let along = ts.clamp(0.0, len_s);
    let at = Pt::new(s0.x + dx * along / len_s, s0.y + dy * along / len_s);
    at.is_finite().then_some(Hit::Point { at, along })
}

/// The segments of a path primitive (Line or Polyline; a closed polyline includes its closing
/// segment), with the path's own end points (none for a closed polyline).
fn segments(prim: &Primitive) -> Option<(Vec<(Pt, Pt)>, Option<(Pt, Pt)>)> {
    match prim {
        Primitive::Line { a, b } => Some((vec![(*a, *b)], Some((*a, *b)))),
        Primitive::Polyline { vertices, closed, .. } => {
            let mut segs: Vec<(Pt, Pt)> = vertices.windows(2).filter_map(|w| Some((*w.first()?, *w.get(1)?))).collect();
            if *closed
                && vertices.len() > 2
                && let (Some(a), Some(b)) = (vertices.last(), vertices.first())
            {
                segs.push((*a, *b));
            }
            if vertices.len() == 1
                && let Some(a) = vertices.first()
            {
                segs.push((*a, *a));
            }
            let ends = if *closed { None } else { prim.path_ends() };
            Some((segs, ends))
        }
        _ => None,
    }
}

fn usable(tol: f64) -> f64 {
    if tol.is_finite() && tol >= 0.0 { tol } else { 0.0 }
}

/// The routes drawn on `page`: route item → (route, where a core on it sits: the wire it carries,
/// else the route itself).
fn routes(doc: &Document, page: PageId) -> BTreeMap<ItemId, (RouteId, CorePosition)> {
    let mut out = BTreeMap::new();
    for r in doc.routes_on(page) {
        if let Some((_, item, _)) = crate::wires::routes::route_item(doc, r) {
            out.insert(item, (r, ecad_model::connectivity::wire_order::core_position(doc, r)));
        }
    }
    out
}

/// How one slash meets one conductor's routes.
#[derive(Default)]
struct Meets {
    /// The first counted crossing.
    first: Option<(f64, Pt)>,
    /// Met only at an end or along a segment (C4, C5).
    touched: bool,
}

fn meet_route(m: &mut Meets, prim: &Primitive, from: Pt, to: Pt, tol: f64) {
    let Some((segs, ends)) = segments(prim) else { return };
    for (a, b) in segs {
        match hit(from, to, a, b, tol) {
            Some(Hit::Point { at, along }) => {
                let at_end = ends.is_some_and(|(e0, e1)| at.near(e0, tol) || at.near(e1, tol));
                if at_end {
                    m.touched = true;
                } else if m.first.is_none_or(|(d, _)| along < d) {
                    m.first = Some((along, at));
                }
            }
            Some(Hit::Along { .. }) => m.touched = true,
            None => {}
        }
    }
}

/// Crossing order: by distance along the slash (a total order: `f64::total_cmp`, then wire ID),
/// then each run of crossings whose neighbours are within `tol` of each other is ordered by wire
/// ID. Both passes are total orders, so sorting never panics and the result is deterministic.
fn order(members: &mut [Crossing], tol: f64) {
    members.sort_by(|x, y| x.along.total_cmp(&y.along).then(x.position.cmp(&y.position)));
    let mut start = 0;
    while start < members.len() {
        let mut end = start + 1;
        while let (Some(prev), Some(next)) = (members.get(end - 1), members.get(end)) {
            if (next.along - prev.along).abs() > tol {
                break;
            }
            end += 1;
        }
        if let Some(run) = members.get_mut(start..end) {
            run.sort_by_key(|m| m.position);
        }
        start = end;
    }
}

/// What the slash `from → to` crosses on `page` (module rules). A slash of no length, or with
/// non-finite ends, crosses nothing.
pub fn crossings(doc: &Document, page: PageId, from: Pt, to: Pt, tol: f64) -> Crossings {
    let tol = usable(tol);
    let mut out = Crossings::default();
    if !(from.is_finite() && to.is_finite()) || from.near(to, tol) {
        return out;
    }
    let routes = routes(doc, page);
    let mut meets: BTreeMap<(RouteId, CorePosition), Meets> = BTreeMap::new();
    let mut ignored: Vec<(f64, ItemId, Pt)> = Vec::new();
    for (id, item) in doc.items().iter().filter(|(_, i)| i.page == page) {
        let ItemKind::Primitive(prim) = &item.kind else { continue };
        match routes.get(id) {
            Some(c) => meet_route(meets.entry(*c).or_default(), prim, from, to, tol),
            None => {
                let Some((segs, _)) = segments(prim) else { continue };
                let first = segs
                    .into_iter()
                    .filter_map(|(a, b)| match hit(from, to, a, b, tol)? {
                        Hit::Point { at, along } => Some((along, at)),
                        Hit::Along { along } => {
                            let len = from.dist(to);
                            let at = Pt::new(from.x + (to.x - from.x) * along / len, from.y + (to.y - from.y) * along / len);
                            Some((along, at))
                        }
                    })
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((along, at)) = first {
                    ignored.push((along, *id, at));
                }
            }
        }
    }
    let lines = crate::wires::routes::LineWires::new(doc);
    for ((r, c), m) in meets {
        match m.first {
            // The wire that runs along the line there; where several do, the one the line stands for.
            Some((along, at)) if c.wire().is_some() => {
                let there = doc.routes().get(&r).and_then(|x| x.along(at)).and_then(|(s, _)| lines.alone_at(r, s));
                out.members.push(Crossing { route: r, position: there.map_or(c, CorePosition::Wire), at, along });
            }
            Some((along, at)) => out.members.push(Crossing { route: r, position: c, at, along }),
            None if m.touched => out.touched.extend(c.wire()),
            None => {}
        }
    }
    order(&mut out.members, tol);
    // Lines side by side between two points are a core each: the first is the wire's, any other gets one of its own.
    let mut first: BTreeMap<WireId, Vec<RouteId>> = BTreeMap::new();
    for m in &mut out.members {
        let Some(w) = m.position.wire() else { continue };
        let there = first.entry(w).or_default();
        if there.iter().any(|r| ecad_model::connectivity::wire_order::both_draw(doc, w, m.route, *r)) {
            m.position = CorePosition::Route { route: m.route, landed: None };
        } else {
            there.push(m.route);
        }
    }
    // A wire drawn by several routes counts once, at its first crossing.
    let mut seen = BTreeSet::new();
    out.members.retain(|m| seen.insert(m.position));
    out.touched.sort_unstable();
    out.touched.dedup();
    out.touched.retain(|c| !seen.contains(&CorePosition::Wire(*c)));
    ignored.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
    out.ignored = ignored.into_iter().map(|(_, i, at)| (i, at)).collect();
    out
}

/// `members` as they are once their cores are placed: one that was on its line for want of a wire has its own.
pub fn placed(doc: &Document, members: &[Crossing]) -> Vec<Crossing> {
    let now = |m: &Crossing| if m.position.wire().is_some() { m.position } else { ecad_model::connectivity::wire_order::core_position(doc, m.route) };
    members.iter().map(|m| Crossing { position: now(m), ..*m }).collect()
}

/// The crossed lines that already have a core in a cable, each with the first such cable.
pub fn blocked(doc: &Document, members: &[Crossing]) -> Vec<(Crossing, CableId)> {
    members.iter().filter_map(|m| cable_at(doc, m.position).map(|k| (*m, k))).collect()
}

/// The first cable with a core at `position`.
pub(crate) fn cable_at(doc: &Document, position: CorePosition) -> Option<CableId> {
    match position {
        CorePosition::Wire(w) => doc.cables_of(w).first().copied(),
        CorePosition::Route { route, .. } => doc.cables_on_route(route).first().copied(),
        CorePosition::Unplaced => None,
    }
}

/// The slash segments of cable `cable` on `page`: the Line items of its representations there.
pub fn slashes_of(doc: &Document, page: PageId, cable: CableId) -> Vec<(ItemId, Pt, Pt)> {
    doc.representations_of(Subject::Cable(cable))
        .filter(|(_, r)| r.page == page)
        .flat_map(|(_, r)| r.items.iter())
        .filter_map(|i| match doc.items().get(i).map(|x| &x.kind) {
            Some(ItemKind::Primitive(Primitive::Line { a, b })) => Some((*i, *a, *b)),
            _ => None,
        })
        .collect()
}

/// How far a slash drawn on to a core it shows goes past it, in millimetres on paper.
const REACH_PAST: f64 = 2.0;
/// The furthest a slash is drawn on to reach a core, in drawing units (longer than any sheet).
const MAX_REACH: f64 = 10_000.0;

/// A cable's slash as its page draws it.
///
/// # Semantics
/// It shows the cores its record names ([`ecad_model::Form::Slash`]) and no other: a core of the cable whose line it
/// happens to cross gets no dot and no label. A named core whose line has moved off the slash is still shown: the slash
/// is drawn on in its own direction to that line ([`ShownSlash::reach`]). One whose line it cannot meet so is `missed`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownSlash {
    pub item: ItemId,
    /// Its two ends as drawn, with what it is drawn on by.
    pub from: Pt,
    pub to: Pt,
    /// Where it meets each core it shows, with the direction of the core's line there, in the cable's core order.
    pub crossings: Vec<(CorePosition, Pt, Pt)>,
    /// The lengths drawn on past its own line.
    pub reach: Vec<(Pt, Pt)>,
    /// The cores it names whose lines it does not meet.
    pub missed: Vec<ecad_model::CoreId>,
}

/// The slashes the representation `r` of cable `c` draws (one for a slash, none for anything else), the lines
/// on the page that carry a core being `prims`.
pub(crate) fn shown_slashes<'p>(
    doc: &Document, c: &ecad_model::Cable, r: &ecad_model::Representation, prims: impl Fn(&ecad_model::Core) -> Vec<&'p Primitive>, tol: f64,
) -> Vec<ShownSlash> {
    let tol = usable(tol);
    let Some(shows) = r.form.slash() else { return Vec::new() };
    let mut out = Vec::new();
    for item in &r.items {
        let Some(ItemKind::Primitive(Primitive::Line { a, b })) = doc.items().get(item).map(|x| &x.kind) else { continue };
        let (a, b, len) = (*a, *b, a.dist(*b));
        if !(len.is_finite() && len > tol) {
            continue;
        }
        let on = |t: f64| Pt::new(a.x + (b.x - a.x) * t / len, a.y + (b.y - a.y) * t / len);
        // How far it is drawn, measured from `a` along it.
        let (mut lo, mut hi) = (0.0_f64, len);
        let past = REACH_PAST * crate::cables::marks::scale(doc);
        let mut slash = ShownSlash { item: *item, from: a, to: b, crossings: Vec::new(), reach: Vec::new(), missed: Vec::new() };
        for m in c.cores.iter().filter(|m| shows.contains(&m.id)) {
            let lines = &prims(m);
            let meets = |from: Pt, to: Pt| {
                let mut meets = Meets::default();
                for prim in lines {
                    meet_route(&mut meets, prim, from, to, tol);
                }
                meets.first
            };
            let at = meets(a, b).map(|(_, at)| at).or_else(|| {
                // Drawn on past either end: the nearer line.
                let after = meets(b, on(len + MAX_REACH)).map(|(d, at)| (d, len + d, at));
                let before = meets(a, on(-MAX_REACH)).map(|(d, at)| (d, -d, at));
                let (_, t, at) = [after, before].into_iter().flatten().min_by(|x, y| x.0.total_cmp(&y.0))?;
                (lo, hi) = if t > len { (lo, hi.max(t + past)) } else { (lo.min(t - past), hi) };
                Some(at)
            });
            match at.and_then(|at| Some((at, direction_at(lines, at, tol)?))) {
                Some((at, d)) => slash.crossings.push((m.position, at, d)),
                None => slash.missed.push(m.id),
            }
        }
        if lo < 0.0 {
            slash.from = on(lo);
            slash.reach.push((slash.from, a));
        }
        if hi > len {
            slash.to = on(hi);
            slash.reach.push((b, slash.to));
        }
        out.push(slash);
    }
    out
}

/// The direction of the segment of `prims` nearest to `at`.
fn direction_at(prims: &[&Primitive], at: Pt, tol: f64) -> Option<Pt> {
    prims
        .iter()
        .filter_map(|p| segments(p))
        .flat_map(|(segs, _)| segs)
        .filter(|(a, b)| !a.near(*b, tol))
        .map(|(a, b)| (distance_to_segment(at, a, b), a, b))
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, a, b)| Pt::new(b.x - a.x, b.y - a.y))
}

/// The slashes of cable `cable` on `page` as drawn there, with their representations.
pub fn shown_on(doc: &Document, page: PageId, cable: CableId, tol: f64) -> Vec<(RepresentationId, ShownSlash)> {
    let Some(c) = doc.cables().get(&cable) else { return Vec::new() };
    if !doc.representations_of(Subject::Cable(cable)).any(|(_, r)| r.page == page && r.form.slash().is_some()) {
        return Vec::new();
    }
    let idx = crate::cables::layout::PageIndex::new(doc, page);
    idx.cable_reps(cable).iter().flat_map(|(id, r)| shown_slashes(doc, c, r, |m| idx.core_prims(doc, m), tol).into_iter().map(|s| (*id, s))).collect()
}

/// The primitive drawing route `r`.
fn line_of(doc: &Document, r: RouteId) -> Option<&Primitive> {
    match &crate::wires::routes::route_item(doc, r)?.2.kind {
        ItemKind::Primitive(p) => Some(p),
        ItemKind::Symbol(_) => None,
    }
}

/// The slash `from → to` as it is drawn once it takes the lines it crosses, `members`.
pub(crate) fn before_it_is_made(doc: &Document, from: Pt, to: Pt, members: &[Crossing], tol: f64) -> ShownSlash {
    let at = |m: &Crossing| Some((m.position, m.at, direction_at(&[line_of(doc, m.route)?], m.at, usable(tol))?));
    ShownSlash { item: ItemId(0), from, to, crossings: members.iter().filter_map(at).collect(), reach: Vec::new(), missed: Vec::new() }
}

/// The cores slash `r` shows whose lines it does not meet, even drawn on ([`ShownSlash::missed`]).
pub(crate) fn missed(doc: &Document, id: RepresentationId, r: &ecad_model::Representation, tol: f64) -> Vec<ecad_model::CoreId> {
    let Subject::Cable(k) = r.subject else { return Vec::new() };
    let Some(c) = doc.cables().get(&k) else { return Vec::new() };
    // The lines at each wire's own ends settle nearly every slash without indexing the page.
    let own = |m: &ecad_model::Core| -> Vec<&Primitive> {
        let routes = match m.position {
            CorePosition::Wire(w) => crate::wires::routes::routes_of_wire(doc, w),
            CorePosition::Route { route, .. } => vec![route],
            CorePosition::Unplaced => Vec::new(),
        };
        let on_page = routes.into_iter().filter(|x| doc.routes().get(x).is_some_and(|x| x.page == r.page));
        on_page.filter_map(|x| line_of(doc, x)).collect()
    };
    let found = |s: Vec<ShownSlash>| -> Vec<ecad_model::CoreId> { s.into_iter().flat_map(|s| s.missed).collect() };
    if found(shown_slashes(doc, c, r, own, tol)).is_empty() {
        return Vec::new();
    }
    found(shown_on(doc, r.page, k, tol).into_iter().filter(|(x, _)| *x == id).map(|(_, s)| s).collect())
}

/// One slash of a cable: where it is, and the cores it shows.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct SlashCores {
    /// The slash's representation.
    pub representation: RepresentationId,
    /// Its page.
    pub page: PageId,
    /// Its place, as a reference gives it (`2/D1`).
    pub at: String,
    /// The cores it shows, in the cable's order: each its label, else its place in the cable.
    pub cores: Vec<String>,
}

/// The slashes of cable `k`, in book order, each with the cores it shows.
pub fn slashes(doc: &Document, k: CableId) -> Vec<SlashCores> {
    let Some(c) = doc.cables().get(&k) else { return Vec::new() };
    let mut out: Vec<SlashCores> = Vec::new();
    for (id, r) in doc.representations_of(Subject::Cable(k)) {
        let Some(shows) = r.form.slash() else { continue };
        let shown = c.cores.iter().enumerate().filter(|(_, m)| shows.contains(&m.id));
        out.push(SlashCores {
            representation: id,
            page: r.page,
            at: crate::cables::place_words(doc, r),
            cores: shown.map(|(i, m)| m.label_str().map_or_else(|| (i + 1).to_string(), str::to_string)).collect(),
        });
    }
    let page = |p: PageId| doc.page_order().iter().position(|x| *x == p).unwrap_or(usize::MAX);
    out.sort_by(|a, b| page(a.page).cmp(&page(b.page)).then_with(|| crate::locations::natural_cmp(&a.at, &b.at)));
    out
}

/// Where each slash of every cable on `page` meets the cores it shows ([`ShownSlash`]): one point per core and slash,
/// from the current geometry. Only the slashes `shown` accepts (by slash item): a slash
/// that is not drawn, because its cable is shown as a fan, has no dots.
pub fn member_crossing_points_where(doc: &Document, page: PageId, tol: f64, shown: impl Fn(ItemId) -> bool) -> Vec<Pt> {
    let idx = crate::cables::layout::PageIndex::new(doc, page);
    idx.cables()
        .filter_map(|(k, reps)| Some((doc.cables().get(&k)?, reps)))
        .flat_map(|(c, reps)| reps.iter().flat_map(|(_, r)| shown_slashes(doc, c, r, |m| idx.core_prims(doc, m), tol)))
        .filter(|s| shown(s.item))
        .flat_map(|s| s.crossings.into_iter().map(|(_, at, _)| at))
        .collect()
}

/// Where a line drawn across a cable's cores (each of `slashes`) crosses them, by the rules above, with the core and the
/// direction of its line there: one entry per core and line, in line order then core order, for each core's line
/// primitives on the page (`prims`), already gathered by the caller (one index per page).
pub(crate) fn member_crossings_with<'p>(
    c: &ecad_model::Cable, slashes: &[(Pt, Pt)], prims: impl Fn(CorePosition) -> &'p [&'p Primitive], tol: f64,
) -> Vec<(CorePosition, Pt, Pt)> {
    let tol = usable(tol);
    let mut out = Vec::new();
    for (from, to) in slashes.iter().copied() {
        if !(from.is_finite() && to.is_finite()) || from.near(to, tol) {
            continue;
        }
        for m in &c.cores {
            let prims = prims(m.position);
            let mut meets = Meets::default();
            for prim in prims {
                meet_route(&mut meets, prim, from, to, tol);
            }
            let Some((_, at)) = meets.first else { continue };
            if let Some(d) = direction_at(prims, at, tol) {
                out.push((m.position, at, d));
            }
        }
    }
    out
}

fn distance_to_segment(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    p.dist(Pt::new(a.x + dx * t, a.y + dy * t))
}

// ---------------------------------------------------------------- words

/// A wire's name: its number, else where it runs (`wire -K1:A1 to -X1:3`); never its id.
pub fn wire_name(doc: &Document, c: WireId) -> String {
    match doc.wires().get(&c).and_then(|x| x.number_text()) {
        Some(t) => t.to_string(),
        None => format!("wire {}", crate::wires::words::wire_ends(doc, c)),
    }
}

/// A core's place by name: its wire's name, else its line with no wire yet: `line from -K1:A1`, or the page it is on.
pub fn position_name(doc: &Document, p: CorePosition) -> String {
    match p {
        CorePosition::Wire(w) => wire_name(doc, w),
        CorePosition::Route { landed: Some(t), .. } => format!("line from {}", crate::wires::words::point_words(doc, t)),
        CorePosition::Route { route, .. } => match doc.routes().get(&route) {
            Some(r) => format!("line on {}", crate::references::cables::page_number_words(doc, r.page)),
            None => "a line".into(),
        },
        CorePosition::Unplaced => "an unplaced core".into(),
    }
}

/// A cable's name: its tag, else `cable (no tag)`.
pub(crate) fn cable_name(doc: &Document, k: CableId) -> String {
    match doc.cables().get(&k).and_then(|x| x.tag_shown()) {
        Some(t) => t,
        None => "cable (no tag)".into(),
    }
}

/// Most names one message lists before `and N more`.
pub const MAX_NAMES: usize = 5;

/// `a, b, c` for at most [`MAX_NAMES`] names, then ` and N more`.
pub fn name_list(names: &[String]) -> String {
    let shown: Vec<&str> = names.iter().take(MAX_NAMES).map(String::as_str).collect();
    let mut out = shown.join(", ");
    if names.len() > MAX_NAMES {
        out.push_str(&format!(" and {} more", names.len() - MAX_NAMES));
    }
    out
}

/// `1 wire` / `3 wires`.
pub fn wires(n: usize) -> String {
    if n == 1 { "1 wire".into() } else { format!("{n} wires") }
}

/// Refusal: the slash crosses no wires (with the count of other objects it crosses).
pub(crate) fn no_wires(ignored: usize) -> String {
    let mut m = "The slash crosses no wires; nothing was created.".to_string();
    match ignored {
        0 => {}
        1 => m.push_str(" It crosses 1 object that is not a wire."),
        n => m.push_str(&format!(" It crosses {n} objects that are not wires.")),
    }
    m
}

/// Refusal: more wires than a cable may hold.
pub fn too_many() -> String {
    format!("The slash crosses more than {MAX_CABLE_MEMBERS} wires; nothing was created.")
}

/// A wire after the word "Wire": its number, else where it runs (so it never reads "Wire wire …").
pub fn bare_wire_name(doc: &Document, c: WireId) -> String {
    match doc.wires().get(&c).and_then(|x| x.number_text()) {
        Some(t) => t.to_string(),
        None => crate::wires::words::wire_ends(doc, c),
    }
}

/// A core's place after the word "Wire": as [`bare_wire_name`], or its line.
pub(crate) fn bare_position_name(doc: &Document, p: CorePosition) -> String {
    match p {
        CorePosition::Wire(w) => bare_wire_name(doc, w),
        CorePosition::Route { .. } | CorePosition::Unplaced => position_name(doc, p),
    }
}

/// Refusal: some wires are already in a cable. `tail` ends the message (`Nothing was created.`).
pub(crate) fn already_in_cable(doc: &Document, blocked: &[(CorePosition, CableId)], tail: &str) -> String {
    match blocked {
        [(w, k)] => {
            let word = if w.wire().is_some() { "Wire " } else { "The " };
            format!(
                "{word}{} is already in {}; a wire can be in only one cable. For another cable, draw a second line beside it. {tail}",
                bare_position_name(doc, *w),
                cable_label(doc, *k)
            )
        }
        _ => {
            let names: Vec<String> = blocked.iter().map(|(w, _)| bare_position_name(doc, *w)).collect();
            format!(
                "Wires {} are already in a cable; a wire can be in only one cable. For another cable, draw a second line beside it. {tail}",
                name_list(&names)
            )
        }
    }
}

/// `cable C1` for a tagged cable, else `cable (no tag)`.
fn cable_label(doc: &Document, k: CableId) -> String {
    match doc.cables().get(&k).and_then(|x| x.tag_shown()) {
        Some(t) => format!("cable {t}"),
        None => cable_name(doc, k),
    }
}

/// The echo after a slash: the first line, then one line each for ignored objects and
/// touched wires when there are any.
pub fn created_lines(doc: &Document, cable: CableId, members: &[CorePosition], ignored: usize, touched: usize) -> Vec<String> {
    let names: Vec<String> = members.iter().map(|c| position_name(doc, *c)).collect();
    let mut out = vec![format!("Cable {} created with {}: {}.", crate::cables::cable_title(doc, cable), wires(members.len()), name_list(&names))];
    match ignored {
        0 => {}
        1 => out.push("1 object that is not a wire was ignored.".into()),
        n => out.push(format!("{n} objects that are not wires were ignored.")),
    }
    match touched {
        0 => {}
        1 => out.push("1 wire touched at its end or along its length was not included.".into()),
        n => out.push(format!("{n} wires touched at their ends or along their length were not included.")),
    }
    out
}
