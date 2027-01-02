//! Joining wires.

use super::*;
use ecad_model::connectivity::earthing::earths;

pub(crate) use super::routes::{end_index, end_point};

/// The way out every join refusal names.
pub(crate) const JOIN_WAY_OUT: &str = "Draw it with join off (join: false), or end it on a connection point.";

/// What one end of a new route meets.
#[derive(Debug, Clone, PartialEq)]
enum Meets {
    /// Nothing there: a deliberate open end.
    Free,
    /// A connection point there.
    Point(ConnectionPointId),
    /// The one free end of another route: the new line extends that route.
    Merge { route: RouteId, end: End },
    /// The middle of route `route` (a T), or its free end where the free ends of several routes
    /// meet; the free ends of `others` there land on `route` too.
    On { route: RouteId, others: Vec<(RouteId, End)> },
}

impl Meets {
    /// The other routes this end changes or lands on.
    fn routes(&self) -> Vec<RouteId> {
        match self {
            Meets::Free | Meets::Point(_) => Vec::new(),
            Meets::Merge { route, .. } => vec![*route],
            Meets::On { route, others } => std::iter::once(*route).chain(others.iter().map(|(r, _)| *r)).collect(),
        }
    }

    /// A merge that cannot be made lands on the route instead.
    fn not_merged(self) -> Meets {
        match self {
            Meets::Merge { route, .. } => Meets::On { route, others: Vec::new() },
            m => m,
        }
    }
}

/// How an end of a drawn line met another line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum JoinHow {
    /// It met that line's open end: the two became one line.
    Merged,
    /// It landed on that line (a T).
    On,
}

/// A planned `wire`: its ops and what the result reports.
#[derive(Debug, Clone)]
pub struct WirePlan {
    pub ops: Vec<Op>,
    /// The route the drawn line now belongs to: a new one, or the one it extends.
    pub route: RouteId,
    /// That route's item.
    pub item: ItemId,
    /// False when the line was merged into an existing route.
    pub created: bool,
    /// The ends that met other routes: (end, the route met, how).
    pub joined: Vec<(End, RouteId, JoinHow)>,
    /// Routes merged into the survivor and removed.
    pub removed: Vec<RouteId>,
    /// Ends on a connection point.
    pub attached: Vec<(End, ConnectionPointId)>,
    /// Reverse T: (point, the route whose free end now lands on the drawn line there).
    pub tees: Vec<(Pt, RouteId)>,
    /// The wire made between the two connection points to carry the tool's potential.
    pub wire: Option<WireId>,
}

/// Whether `a`-`b`-`c` runs straight on through `b` (one line, same direction).
fn straight(a: Pt, b: Pt, c: Pt) -> bool {
    let (u, v) = (Pt::new(b.x - a.x, b.y - a.y), Pt::new(c.x - b.x, c.y - b.y));
    let (lu, lv) = (u.x.hypot(u.y), v.x.hypot(v.y));
    let cross = u.x * v.y - u.y * v.x;
    let dot = u.x * v.x + u.y * v.y;
    lu > 0.0 && lv > 0.0 && cross.abs() <= 1e-9 * lu * lv && dot > 0.0
}

/// `a` (ending at a point P) followed by `b` (starting at P): P once, dropped when the two
/// segments meeting there are one straight line.
fn joined(mut a: Vec<Pt>, b: &[Pt]) -> Vec<Pt> {
    let Some((p, rest)) = b.split_first() else { return a };
    if a.is_empty() {
        a.push(*p);
    }
    let at = a.len().saturating_sub(1);
    a.extend_from_slice(rest);
    if let (Some(prev), Some(mid), Some(next)) = (at.checked_sub(1).and_then(|i| a.get(i)), a.get(at), a.get(at + 1))
        && straight(*prev, *mid, *next)
    {
        a.remove(at);
    }
    a
}

/// Drops each point that is where the one before it is: a line has no segment without a length, and its end comes from the
/// next place it goes to.
fn drop_repeats(points: &mut Vec<Pt>) {
    points.dedup_by(|a, b| a.near(*b, 1e-9));
}

fn reversed(v: &[Pt]) -> Vec<Pt> {
    v.iter().rev().copied().collect()
}

/// The points of a route (`cv`, free end `open`) with `add` (starting at that end) joined on, so
/// the route keeps its direction.
fn merged_route(cv: &[Pt], open: End, add: &[Pt]) -> Vec<Pt> {
    match open {
        End::B => joined(cv.to_vec(), add),
        End::A => joined(reversed(add), cv),
    }
}

/// Whether a route end at `at` is quiet (a cable reference end): never joined.
pub(super) fn is_quiet(doc: &Document, quiet: &[Pt], at: Pt) -> bool {
    quiet.iter().any(|q| q.near(at, on_wire(doc)))
}

/// The route on `page` whose interior (not an end) passes within [`on_wire`] of `at`, the nearest.
pub(crate) fn interior_route_at(doc: &Document, page: PageId, at: Pt) -> Option<OnRoute> {
    route_at(doc, page, at, on_wire(doc), None).filter(|on| {
        doc.routes().get(&on.route).and_then(Route::end_points).is_some_and(|[f, l]| !f.near(on.at, on_wire(doc)) && !l.near(on.at, on_wire(doc)))
    })
}

/// The net of the wires route `r` carries.
fn route_net_key(doc: &Document, r: RouteId) -> Option<ecad_model::NetKey> {
    wire_of_route(doc, r).and_then(|w| doc.connectivity().net_of_conductor(w))
}

/// The net of the wires route `r` carries.
pub(super) fn route_net(doc: &Document, r: RouteId) -> Option<&ecad_model::NetData> {
    route_net_key(doc, r).and_then(|n| doc.connectivity().net(n))
}

/// The potential line `r` carries: that of its wire when it carries one, else the one chosen for it while it has a
/// free end.
pub fn line_potential(doc: &Document, r: RouteId) -> Option<String> {
    match wire_of_route(doc, r) {
        Some(w) => ecad_model::connectivity::earthing::potential_of_wire(doc, w)?.name,
        None => doc.routes().get(&r).and_then(|x| x.potential).map(|p| doc.settings().wiring.potential_name(p)),
    }
}

/// The potential connection point `t` is on.
pub fn point_potential(doc: &Document, t: ConnectionPointId) -> Option<String> {
    ecad_model::connectivity::earthing::potential_at(doc, t)?.name
}

/// Every line that carries potential `name` (by [`line_potential`]), in ID order; each net's potential is worked out once, and each line's
/// on a net that joins a return to earth.
pub fn lines_of_potential(doc: &Document, name: &str) -> Vec<RouteId> {
    let mut nets: std::collections::HashMap<ecad_model::NetKey, bool> = std::collections::HashMap::new();
    let is = |r: RouteId| line_potential(doc, r).is_some_and(|x| x.eq_ignore_ascii_case(name));
    let earthed = |k: ecad_model::NetKey| doc.connectivity().net(k).is_some_and(|n| ecad_model::connectivity::earthing::is_earthed(doc, n));
    doc.routes()
        .keys()
        .copied()
        .filter(|r| match route_net_key(doc, *r).filter(|k| !earthed(*k)) {
            Some(k) => *nets.entry(k).or_insert_with(|| is(*r)),
            None => is(*r),
        })
        .collect()
}

/// Refuse joining the line that `m` meets with a new line of potential `potential`. One that lands on the line may earth a return; two lines
/// that become one have one potential.
fn merge_potential(doc: &Document, m: &Meets, potential: Option<&str>) -> Result<(), CmdError> {
    let (Meets::Merge { route, .. } | Meets::On { route, .. }) = m else { return Ok(()) };
    let theirs = line_potential(doc, *route);
    if let (Some(x), Some(y)) = (theirs.as_deref(), potential)
        && !x.eq_ignore_ascii_case(y)
        && !(matches!(m, Meets::On { .. }) && earths(doc, x, y))
    {
        return Err(CmdError::refused(format!("That wire carries {x} and this one {y}; joining them would short them. {JOIN_WAY_OUT}")));
    }
    Ok(())
}

/// Refuse joining routes `a` and `b` into one: they carry different potentials (their nets', or the ones
/// chosen for lines with a free end), or both have fixed numbers that differ.
pub(crate) fn join_sense(doc: &Document, a: RouteId, b: RouteId) -> Result<(), CmdError> {
    let (ka, kb) = (route_net_key(doc, a), route_net_key(doc, b));
    if ka.is_some() && ka == kb {
        return Ok(());
    }
    if let (Some(px), Some(py)) = (line_potential(doc, a), line_potential(doc, b))
        && !px.eq_ignore_ascii_case(&py)
    {
        return Err(CmdError::refused(format!("That wire carries {px} and this one {py}; joining them would short them. {JOIN_WAY_OUT}")));
    }
    let (Some(ka), Some(kb)) = (ka, kb) else { return Ok(()) };
    let conn = doc.connectivity();
    let (Some(x), Some(y)) = (conn.net(ka), conn.net(kb)) else { return Ok(()) };
    if ecad_model::connectivity::wiring::net_fixed(x) && ecad_model::connectivity::wiring::net_fixed(y) {
        let (fx, fy) = (
            ecad_model::connectivity::wiring::net_number(doc, x).unwrap_or_default(),
            ecad_model::connectivity::wiring::net_number(doc, y).unwrap_or_default(),
        );
        if fx != fy {
            return Err(CmdError::refused(format!("Both wires have fixed numbers of their own ({fx} and {fy}). {JOIN_WAY_OUT}")));
        }
    }
    Ok(())
}

/// The free route ends at `at` on `page` that a new line may join (not quiet ones).
pub(crate) fn joinable_ends_at(doc: &Document, page: PageId, at: Pt, quiet: &[Pt]) -> Vec<(RouteId, End)> {
    loose_ends_at(doc, page, at, on_wire(doc)).into_iter().filter(|(r, e)| end_point(doc, *r, *e).is_some_and(|p| !is_quiet(doc, quiet, p))).collect()
}

/// What the end of a new line at `at` meets, and the point it snaps to.
fn meet_at(doc: &Document, page: PageId, at: Pt, quiet: &[Pt]) -> (Meets, Pt) {
    let loose = joinable_ends_at(doc, page, at, quiet);
    if let Some(on) = interior_route_at(doc, page, at) {
        let others = loose.into_iter().filter(|(r, _)| *r != on.route).collect();
        return (Meets::On { route: on.route, others }, on.at);
    }
    match loose.as_slice() {
        [] => (Meets::Free, at),
        [(r, e)] => (Meets::Merge { route: *r, end: *e }, end_point(doc, *r, *e).unwrap_or(at)),
        [(r, e), rest @ ..] => {
            let others = rest.iter().filter(|(x, _)| x != r).copied().collect();
            (Meets::On { route: *r, others }, end_point(doc, *r, *e).unwrap_or(at))
        }
    }
}

/// The free ends of other routes on `page` that lie on the interior of path `v`,
/// each as (segment index, distance along it, point, route, end), in order along the
/// path.
fn ends_on_path(doc: &Document, page: PageId, v: &[Pt], quiet: &[Pt]) -> Vec<(usize, f64, Pt, RouteId, End)> {
    let (Some(first), Some(last)) = (v.first().copied(), v.last().copied()) else { return Vec::new() };
    // A grid of the new line's segments (no segment-by-segment test of every end
    // on the page): an end is tested only against the segments in its cell.
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
    let mut long: Vec<usize> = Vec::new();
    for (i, w) in v.windows(2).enumerate() {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        let (Some(lo), Some(hi)) = (
            looks_cell(Pt::new(a.x.min(b.x) - on_wire(doc), a.y.min(b.y) - on_wire(doc))),
            looks_cell(Pt::new(a.x.max(b.x) + on_wire(doc), a.y.max(b.y) + on_wire(doc))),
        ) else {
            continue;
        };
        let n = (hi.0.saturating_sub(lo.0).saturating_add(1)).saturating_mul(hi.1.saturating_sub(lo.1).saturating_add(1));
        if usize::try_from(n).map_or(true, |n| n > LOOKS_MAX_CELLS) {
            long.push(i);
            continue;
        }
        for x in lo.0..=hi.0 {
            for y in lo.1..=hi.1 {
                grid.entry((x, y)).or_default().push(i);
            }
        }
    }
    let mut out: Vec<(usize, f64, Pt, RouteId, End)> = Vec::new();
    for r in doc.routes_on(page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        for (end, e) in End::BOTH.into_iter().zip(route.ends) {
            let Some(q) = end_point(doc, r, end) else { continue };
            if e != RouteEnd::Free || !q.is_finite() || q.near(first, on_wire(doc)) || q.near(last, on_wire(doc)) || is_quiet(doc, quiet, q) {
                continue;
            }
            let Some(cell) = looks_cell(q) else { continue };
            let mut segs: Vec<usize> = grid.get(&cell).into_iter().flatten().chain(long.iter()).copied().collect();
            segs.sort_unstable();
            segs.dedup();
            let hit = segs.into_iter().find_map(|i| {
                let (s, e) = (*v.get(i)?, *v.get(i + 1)?);
                let (on, d) = on_segment(q, s, e);
                (d <= on_wire(doc) && on.is_finite()).then(|| (i, s.dist(on)))
            });
            if let Some((i, along)) = hit {
                out.push((i, along, q, r, end));
            }
        }
    }
    out.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)).then(x.3.cmp(&y.3)));
    out
}

/// The inputs of [`plan_wire`] besides the document and IDs.
#[derive(Debug, Clone)]
pub struct WireInput<'a> {
    pub page: PageId,
    pub style: Style,
    pub points: Vec<Pt>,
    pub potential: Option<&'a str>,
    /// Join ends that meet other routes.
    pub join: bool,
    /// The project tolerance (an end on a connection point).
    pub tol: f64,
    /// The page's quiet ends (cable reference ends): never joined.
    pub quiet: &'a [Pt],
    /// Most points a route may have, and most route ends one line may cross.
    pub max_points: usize,
}

/// Plan drawing a line: a route whose ends land on connection
/// points (a terminal's on the side the line comes from, the end moved onto its circle), and with `join` on other
/// routes: an end on another route's free end extends that route
/// (two such ends make the two routes one), an end on a route's middle lands there (a T), and free
/// ends of other routes lying on the line land on it (the reverse T). The wires come from the
/// commit's rewrite pass; a line from one connection point straight to another also makes that
/// wire, to carry the tool's potential. A point given twice in a row counts once.
///
/// # Errors
/// The refusals (points all in one place, potentials, fixed numbers, too many points or ends crossed);
/// nothing is planned then.
pub fn plan_wire(doc: &Document, ids: &mut IdAllocator, input: WireInput<'_>) -> Result<WirePlan, CmdError> {
    let WireInput { page, style, points: mut pts, potential, join, tol, quiet, max_points } = input;
    drop_repeats(&mut pts);
    let one_place = || CmdError::refused("A wire needs two points in different places.");
    let (Some(first), Some(last), true) = (pts.first().copied(), pts.last().copied(), pts.len() >= 2) else { return Err(one_place()) };
    let mut shown = ShownOnce::new(doc, page);
    // 1. The ends.
    let mut meets: Vec<Meets> = Vec::with_capacity(2);
    let n = pts.len();
    // Each end's next point along the line: a terminal takes the end on the side the line comes from.
    let towards = [pts.get(1).copied().unwrap_or(first), n.checked_sub(2).and_then(|k| pts.get(k)).copied().unwrap_or(last)];
    for (i, at) in [first, last].into_iter().enumerate() {
        let toward = towards.get(i).copied().unwrap_or(at);
        let (m, p) = if let Some((t, q)) = shown.landing(at, toward, tol) {
            (Meets::Point(t), q)
        } else if join {
            meet_at(doc, page, at, quiet)
        } else {
            (Meets::Free, at)
        };
        let slot = if i == 0 { pts.first_mut() } else { pts.last_mut() };
        if let Some(s) = slot {
            *s = p;
        }
        meets.push(m);
    }
    // An end moved onto a terminal's circle may meet the point after it.
    drop_repeats(&mut pts);
    if pts.len() < 2 {
        return Err(one_place());
    }
    let mut mb = meets.pop().unwrap_or(Meets::Free);
    let mut ma = meets.pop().unwrap_or(Meets::Free);
    // 2. The reverse T: free ends lying on the line's interior land on it.
    let tees: Vec<(Pt, RouteId, End)> = if join {
        ends_on_path(doc, page, &pts, quiet)
            .into_iter()
            .filter(|(_, _, q, _, _)| shown.connection_point_at(*q, tol).is_none())
            .map(|(_, _, q, r, e)| (q, r, e))
            .collect()
    } else {
        Vec::new()
    };
    if tees.len() > max_points {
        return Err(CmdError::refused(format!("This wire crosses more than {max_points} wire ends; draw it in parts.")));
    }
    // A route merged into the line must not also land on it, or be landed on by its other end:
    // that end lands on the route instead.
    let tee_routes: BTreeSet<RouteId> = tees.iter().map(|(_, r, _)| *r).collect();
    let clash = |m: &Meets, other: &Meets| match m {
        Meets::Merge { route, .. } => tee_routes.contains(route) || other.routes().contains(route),
        _ => false,
    };
    let (clash_a, clash_b) = (clash(&ma, &mb), clash(&mb, &ma));
    if clash_a {
        ma = ma.not_merged();
    }
    if clash_b {
        mb = mb.not_merged();
    }
    if let (Meets::Merge { route: a, .. }, Meets::Merge { route: b, .. }) = (&ma, &mb) {
        let lands = |x: RouteId, y: RouteId| doc.routes().get(&x).is_some_and(|r| r.ends.iter().any(|e| e.route() == Some(y)));
        if lands(*a, *b) || lands(*b, *a) {
            mb = mb.not_merged();
        }
    }
    // Joining at an open end or landing on a line's middle (a T) joins the nets alike.
    for m in [&ma, &mb] {
        merge_potential(doc, m, potential)?;
    }
    if let (Meets::Merge { route: a, .. }, Meets::Merge { route: b, .. }) = (&ma, &mb) {
        join_sense(doc, *a, *b)?;
    }
    let (pa, pb) = (pts.first().copied().unwrap_or(first), pts.last().copied().unwrap_or(last));
    let end_of = |m: &Meets, at: Pt| match m {
        Meets::Point(t) => RouteEnd::Point(*t),
        Meets::On { route, .. } => RouteEnd::On { route: *route, at },
        Meets::Free | Meets::Merge { .. } => RouteEnd::Free,
    };
    let (ea, eb) = (end_of(&ma, pa), end_of(&mb, pb));
    let too_long = || CmdError::refused(format!("The joined wire would have more than {max_points} points."));
    let mut ops: Vec<Op> = Vec::new();
    let mut tail: Vec<Op> = Vec::new();
    let mut edits = RouteEdits::new(doc);
    let mut removed = Vec::new();
    let mut joined_ends = Vec::new();
    // 3. The route that holds the line.
    let (holder, item, created) = match (&ma, &mb) {
        (Meets::Merge { route: r1, end: e1 }, Meets::Merge { route: r2, end: e2 }) => {
            // Both ends meet free ends of two routes: one route, the one at end A.
            let o = doc.routes().get(r2).ok_or(CmdError::NotFound(Noun::Wire))?;
            let o_from_end = if *e2 == End::A { o.points.clone() } else { reversed(&o.points) };
            let far = o.ends.get(end_index(e2.other())).copied().unwrap_or(RouteEnd::Free);
            let s = edits.get(*r1).ok_or(CmdError::NotFound(Noun::Wire))?;
            let points = merged_route(&s.points, *e1, &joined(pts.clone(), &o_from_end));
            if points.len() > max_points {
                return Err(too_long());
            }
            s.points = points;
            if let Some(x) = s.ends.get_mut(end_index(*e1)) {
                *x = far;
            }
            // The line at end B goes into this one, with the potential chosen for it.
            if s.potential.is_none() {
                s.potential.clone_from(&o.potential);
            }
            edits.retarget_tees(*r2, *r1);
            tail = remove_route_ops(doc, *r2);
            edits.forget(*r2);
            removed.push(*r2);
            joined_ends.push((End::A, *r1, JoinHow::Merged));
            joined_ends.push((End::B, *r2, JoinHow::Merged));
            let item = route_item(doc, *r1).map(|(_, i, _)| i).ok_or(CmdError::refused("The wire has no drawing on this page."))?;
            (*r1, item, false)
        }
        (Meets::Merge { route, end }, _) | (_, Meets::Merge { route, end }) => {
            let at_a = matches!(ma, Meets::Merge { .. });
            let (add, far) = if at_a { (pts.clone(), eb) } else { (reversed(&pts), ea) };
            let s = edits.get(*route).ok_or(CmdError::NotFound(Noun::Wire))?;
            let points = merged_route(&s.points, *end, &add);
            if points.len() > max_points {
                return Err(too_long());
            }
            s.points = points;
            if let Some(x) = s.ends.get_mut(end_index(*end)) {
                *x = far;
            }
            joined_ends.push((if at_a { End::A } else { End::B }, *route, JoinHow::Merged));
            let item = route_item(doc, *route).map(|(_, i, _)| i).ok_or(CmdError::refused("The wire has no drawing on this page."))?;
            (*route, item, false)
        }
        _ => {
            if pts.len() > max_points {
                return Err(CmdError::refused(format!("A wire has at most {max_points} points.")));
            }
            let (r, i, add) = add_route(ids, page, style, pts.clone(), [ea, eb]);
            ops.extend(add);
            (r, i, true)
        }
    };
    // 4. What lands where.
    let mut attached = Vec::new();
    for (end, m, at) in [(End::A, &ma, pa), (End::B, &mb, pb)] {
        match m {
            Meets::Point(t) => {
                if let Some(refused) = crate::continuations::second_landing(doc, *t) {
                    return Err(refused);
                }
                attached.push((end, *t));
            }
            Meets::On { route, others } => {
                joined_ends.push((end, *route, JoinHow::On));
                for (r, e) in others {
                    edits.set_end(*r, *e, RouteEnd::On { route: *route, at });
                }
            }
            Meets::Free | Meets::Merge { .. } => {}
        }
    }
    let mut landed = Vec::new();
    for (q, r, e) in &tees {
        edits.set_end(*r, *e, RouteEnd::On { route: holder, at: *q });
        landed.push((*q, *r));
    }
    // 5. The tool's potential, on the wire between two connection points: the row of that name (added here when new).
    let potential = match potential.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => {
            let (id, row) = crate::wires::new_potential::potential_ref(doc, v)?;
            ops.extend(row);
            Some(id)
        }
        None => None,
    };
    let mut wire = None;
    if created
        && let (Some(v), Meets::Point(a), Meets::Point(b)) = (potential, &ma, &mb)
        && a != b
        && wire_between(doc, *a, *b).is_none()
    {
        let (id, net, conductor): (WireId, NetId, ConductorId) = (ids.fresh(), ids.fresh(), ids.fresh());
        let mut w = Wire::new(net, conductor, *a, *b);
        w.potential = Some(v);
        ops.push(Op::CreateWire { id, wire: w });
        wire = Some(id);
    }
    // A line that makes no wire here keeps the tool's potential until the wire it becomes takes it (the rewrite
    // pass hands it over); a line drawn on from a free end keeps the one it has.
    if wire.is_none()
        && let Some(v) = potential
    {
        if created {
            for op in &mut ops {
                if let Op::AddRoute { id, route } = op
                    && *id == holder
                {
                    route.potential = Some(v);
                }
            }
        } else if let Some(s) = edits.get(holder)
            && s.potential.is_none()
        {
            s.potential = Some(v);
        }
    }
    ops.extend(edits.ops());
    ops.extend(tail);
    // The first wire to land on a continuation arrow that points at it turns the arrow to face away, in this
    // transaction ([`crate::continuations::face_away`]).
    for (end, t) in &attached {
        let next = match end {
            End::A => pts.get(1),
            End::B => pts.len().checked_sub(2).and_then(|i| pts.get(i)),
        };
        if let Some(next) = next.copied()
            && let Some((_, op)) = crate::continuations::face_away(doc, page, *t, next)
        {
            ops.push(op);
        }
    }
    Ok(WirePlan { ops, route: holder, item, created, joined: joined_ends, removed, attached, tees: landed, wire })
}

/// A planned merge of two free route ends that meet (`joinwires`).
#[derive(Debug, Clone)]
pub struct EndJoin {
    pub ops: Vec<Op>,
    pub survivor: RouteId,
    pub removed: RouteId,
}

/// Plan merging the free ends `a` and `b` of two routes that meet into one route:
/// the lower route ID survives and takes the other's points and far end; routes landing on
/// the other land on it; the other is removed. `Ok(None)` when one of them lands on the other (the
/// caller lands one end on the other route instead).
///
/// # Errors
/// One route's two ends; a route too long; the refusals of a wire plan.
pub fn plan_end_join(doc: &Document, a: (RouteId, End), b: (RouteId, End), max_points: usize) -> Result<Option<EndJoin>, CmdError> {
    if a.0 == b.0 {
        return Err(CmdError::refused(format!("Both ends belong to one wire: joining them would close it into a loop. {JOIN_WAY_OUT}")));
    }
    let lands = |x: RouteId, y: RouteId| doc.routes().get(&x).is_some_and(|r| r.ends.iter().any(|e| e.route() == Some(y)));
    if lands(a.0, b.0) || lands(b.0, a.0) {
        return Ok(None);
    }
    join_sense(doc, a.0, b.0)?;
    let ((s, es), (o, eo)) = if a.0 < b.0 { (a, b) } else { (b, a) };
    let ro = doc.routes().get(&o).ok_or(CmdError::NotFound(Noun::Wire))?;
    // The other route's free end lies on the survivor's (within on_wire): it starts there.
    let mut add = if eo == End::A { ro.points.clone() } else { reversed(&ro.points) };
    if let (Some(first), Some(at)) = (add.first_mut(), end_point(doc, s, es)) {
        *first = at;
    }
    let far = ro.ends.get(end_index(eo.other())).copied().unwrap_or(RouteEnd::Free);
    let mut edits = RouteEdits::new(doc);
    let rs = edits.get(s).ok_or(CmdError::NotFound(Noun::Wire))?;
    let points = merged_route(&rs.points, es, &add);
    if points.len() > max_points {
        return Err(CmdError::refused(format!("The joined wire would have more than {max_points} points.")));
    }
    rs.points = points;
    if let Some(x) = rs.ends.get_mut(end_index(es)) {
        *x = far;
    }
    edits.retarget_tees(o, s);
    edits.forget(o);
    let mut ops = edits.ops();
    ops.extend(remove_route_ops(doc, o));
    Ok(Some(EndJoin { ops, survivor: s, removed: o }))
}

/// The nearest free route end on `page` within `tol` of `p` that a new line may join (not a quiet
/// one): the Wire tool snaps a click there.
pub fn open_end_near(doc: &Document, page: PageId, p: Pt, tol: f64, quiet: &[Pt]) -> Option<Pt> {
    let mut best: Option<(f64, Pt)> = None;
    for r in doc.routes_on(page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        for (end, e) in End::BOTH.into_iter().zip(route.ends) {
            let Some(q) = end_point(doc, r, end) else { continue };
            let d = q.dist(p);
            if e == RouteEnd::Free && d <= tol && !is_quiet(doc, quiet, q) && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, q));
            }
        }
    }
    best.map(|(_, q)| q)
}

/// What the Wire tool shows at an end point `at`: the point, the word (`join`,
/// `tee`, or the first words of a refusal such as `0V ≠ 24V`) and whether it is refused; `None`
/// when the end would stay open.
pub fn join_preview(doc: &Document, page: PageId, at: Pt, quiet: &[Pt], potential: Option<&str>) -> Option<(Pt, String, bool)> {
    let (m, p) = meet_at(doc, page, at, quiet);
    match m {
        Meets::Free | Meets::Point(_) => None,
        Meets::Merge { route, .. } => {
            let theirs = route_net(doc, route).and_then(|_| line_potential(doc, route));
            match (theirs, potential) {
                (Some(x), Some(y)) if !x.eq_ignore_ascii_case(y) => Some((p, format!("{x} \u{2260} {y}"), true)),
                _ => Some((p, "join".into(), false)),
            }
        }
        Meets::On { .. } => Some((p, "tee".into(), false)),
    }
}

/// The cell size of [`looks_connected_on_page`]'s grid, millimetres.
const LOOKS_CELL_MM: f64 = 10.0;
/// Most cells one segment enters in that grid (a hostile huge segment costs no more than a page);
/// a longer segment is checked against every end instead.
const LOOKS_MAX_CELLS: usize = 4_096;

fn looks_cell(p: Pt) -> Option<(i64, i64)> {
    p.is_finite().then(|| ((p.x / LOOKS_CELL_MM).floor() as i64, (p.y / LOOKS_CELL_MM).floor() as i64))
}

/// The free route ends on `page` that look connected: lying on another route's
/// end or interior, not quiet (a cable reference end). One point per place, in route order.
///
/// # Semantics
/// Computed during the page's projection from that page's routes only (the page index), with a
/// grid of their segments, so the cost follows the page, never the project.
pub fn looks_connected_on_page(doc: &Document, page: PageId, quiet: &[Pt]) -> Vec<Pt> {
    let routes: Vec<&Route> = doc.routes_on(page).filter_map(|r| doc.routes().get(&r)).collect();
    let mut grid: std::collections::HashMap<(i64, i64), Vec<(usize, usize)>> = std::collections::HashMap::new();
    let mut long: Vec<(usize, usize)> = Vec::new();
    for (r, route) in routes.iter().enumerate() {
        for (s, w) in route.points.windows(2).enumerate() {
            let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
            let (Some(lo), Some(hi)) = (
                looks_cell(Pt::new(a.x.min(b.x) - on_wire(doc), a.y.min(b.y) - on_wire(doc))),
                looks_cell(Pt::new(a.x.max(b.x) + on_wire(doc), a.y.max(b.y) + on_wire(doc))),
            ) else {
                continue;
            };
            let n = (hi.0.saturating_sub(lo.0).saturating_add(1)).saturating_mul(hi.1.saturating_sub(lo.1).saturating_add(1));
            if usize::try_from(n).map_or(true, |n| n > LOOKS_MAX_CELLS) {
                long.push((r, s));
                continue;
            }
            for x in lo.0..=hi.0 {
                for y in lo.1..=hi.1 {
                    grid.entry((x, y)).or_default().push((r, s));
                }
            }
        }
    }
    let mut out: Vec<Pt> = Vec::new();
    for (r, route) in routes.iter().enumerate() {
        for (at, e) in [route.points.first(), route.points.last()].into_iter().zip(route.ends) {
            let Some(at) = at.copied() else { continue };
            if e != RouteEnd::Free || is_quiet(doc, quiet, at) || out.iter().any(|q| q.near(at, on_wire(doc))) {
                continue;
            }
            let Some(cell) = looks_cell(at) else { continue };
            let near = grid.get(&cell).into_iter().flatten().chain(long.iter()).any(|(o, s)| {
                if *o == r {
                    return false;
                }
                let Some(ov) = routes.get(*o).map(|x| &x.points) else { return false };
                let (Some(a), Some(b)) = (ov.get(*s), ov.get(s + 1)) else { return false };
                let (q, d) = on_segment(at, *a, *b);
                d <= on_wire(doc) && q.is_finite()
            });
            if near {
                out.push(at);
            }
        }
    }
    out
}
