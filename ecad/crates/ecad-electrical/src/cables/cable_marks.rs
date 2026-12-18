//! Cable marks: a twisted pair's crossing or a screen's ring drawn on a cable's cores. Each is one library symbol with
//! no connection points ([`crate::symbols::Kind::CableMark`]), placed as a `cable-mark` representation of its cable, so
//! it never touches a net and the cores stay listed under the cable. It works on any core line: a cable drawn as text,
//! or cores with no slash.
//!
//! # Semantics
//! - **Its cores**: the two cores of the cable a mark sits on, found across the cores at its place. Where the cable's
//!   cores are grouped (a cable type's pairs), the group of the nearest core decides; with no groups, the two nearest.
//! - **Fit**: the symbol is drawn for cores 5 mm apart; its placement turns and scales it onto the two cores found.
//! - **Twist**: the cores really cross under a twist mark, so each core line is drawn broken across the mark's extent
//!   (the bounding box of its symbol's drawing) and the symbol draws the crossing ([`breaks`]). Worked out from the
//!   mark's place and extent each time the page is drawn; nothing about the break is stored, and the routes, nets and
//!   wire list stay as they are.
//! - **Screen**: a ring round the two cores; the cores run on through it.

use std::collections::BTreeMap;

use ecad_model::{
    CableId, CorePosition, Document, Form, Item, ItemId, ItemKind, Op, PageId, Placement, Primitive, Pt, Representation, RepresentationId, Role,
    Subject, SymbolInstance,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cables::layout::{PageIndex, key};
use crate::commands::input::Point;
use crate::commands::run::{Access, Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::symbols::{Starter, StarterKey};
use ecad_model::geometry::units::Radians;

/// The core pitch the mark symbols are drawn for: their cores at x = ±2.5.
const PITCH: f64 = 5.0;
/// How far across the cores a mark looks for its two, each way from its place, in millimetres on paper.
const REACH: f64 = 20.0;
/// How far past its drawing a twist's break reaches across the cores, in the symbol's millimetres.
const BREAK_MARGIN: f64 = 0.5;

/// The prompt keyword that switches Cable mark to the screen ([`TWIST_KEYWORD`] back to the twist).
pub const SCREEN_KEYWORD: &str = "Screen";
/// The prompt keyword that switches Cable mark to the twist.
pub const TWIST_KEYWORD: &str = "Twist";

/// What a mark is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MarkSymbol {
    /// A twisted pair: the two cores cross.
    Twist,
    /// A screen: a ring round the two cores.
    Screen,
}

impl MarkSymbol {
    fn key(self) -> StarterKey {
        match self {
            MarkSymbol::Twist => StarterKey::Twist,
            MarkSymbol::Screen => StarterKey::Screen,
        }
    }
}

/// Where a mark goes: its placement and the two cores it sits on.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub placement: Placement,
    pub cores: [CorePosition; 2],
}

/// The two cores of cable `k` a mark at `at` on `page` sits on, and the placement that lays a mark symbol on them.
/// `degrees` is the cores' direction there (0: up the page, 90: across); `None` reads it from the nearest core line.
///
/// # Errors
/// No such cable; no core of it near `at`; fewer than two of its cores across the cores there; a grouped core whose
/// partner is not under the mark.
pub fn fit(doc: &Document, page: PageId, k: CableId, at: Pt, degrees: Option<f64>, tol: f64) -> Result<Fit, CmdError> {
    let c = doc.cables().get(&k).ok_or(CmdError::refused("No such cable."))?;
    let tag = crate::cables::slash::cable_name(doc, k);
    let idx = PageIndex::new(doc, page);
    let reach = REACH * crate::cables::marks::scale(doc);
    let along = match degrees {
        Some(d) => {
            let (s, co) = Radians::from(ecad_model::geometry::units::Degrees(d)).sin_cos();
            Pt::new(-s, co)
        }
        None => nearest_direction(c, &idx, at, reach).ok_or_else(|| CmdError::refused(format!("No core of {tag} is drawn near that place.")))?,
    };
    let across = Pt::new(along.y, -along.x);
    let (from, to) = (Pt::new(at.x - across.x * reach, at.y - across.y * reach), Pt::new(at.x + across.x * reach, at.y + across.y * reach));
    let mut hits: Vec<(CorePosition, Pt)> =
        crate::cables::slash::member_crossings_with(c, &[(from, to)], |w| idx.route_prims(w), tol).into_iter().map(|(w, p, _)| (w, p)).collect();
    hits.sort_by(|a, b| a.1.dist(at).total_cmp(&b.1.dist(at)));
    hits.dedup_by(|a, b| key(a.0) == key(b.0));
    let Some(&(first, p1)) = hits.first() else {
        return Err(CmdError::refused(format!("No core of {tag} is drawn across that place.")));
    };
    let group_of = |w: CorePosition| c.cores.iter().find(|m| key(m.position) == key(w)).and_then(|m| m.group);
    let second = match group_of(first) {
        Some(g) => hits.iter().skip(1).find(|(w, _)| group_of(*w) == Some(g)).copied().ok_or_else(|| {
            CmdError::refused(format!("The mark sits on a core of {tag} whose pair is not under it. Place it across both cores of the pair."))
        })?,
        None => hits.get(1).copied().ok_or_else(|| {
            CmdError::refused(format!("A cable mark sits on two cores; only one core of {tag} is under that place. Place it between two cores."))
        })?,
    };
    let (w2, p2) = second;
    let d = p1.dist(p2);
    if !(d.is_finite() && d > tol.max(1e-9)) {
        return Err(CmdError::refused(format!("The two cores of {tag} there are drawn on top of each other.")));
    }
    // The symbol's x axis runs from one core to the other; its y axis along them.
    let (a, b) = if (p1.x, p1.y) <= (p2.x, p2.y) { (p1, p2) } else { (p2, p1) };
    let placement = Placement {
        origin: Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
        rotation: Radians((b.y - a.y).atan2(b.x - a.x)),
        mirror: false,
        scale: d / PITCH,
    };
    Ok(Fit { placement, cores: [first, w2] })
}

/// The cable whose core line on `page` is drawn nearest `at`, within the reach a mark looks across.
pub fn cable_near(doc: &Document, page: PageId, at: Pt) -> Option<CableId> {
    let idx = PageIndex::new(doc, page);
    let reach = REACH * crate::cables::marks::scale(doc);
    let mut best: Option<(f64, CableId)> = None;
    for (k, c) in doc.cables() {
        for m in &c.cores {
            for (_, prim) in idx.route_items(m.position) {
                for (a, b) in segments(prim) {
                    let d = ecad_model::geometry::geom::nearest_on_segment(at, a, b).dist(at);
                    if d <= reach && best.is_none_or(|(e, _)| d < e) {
                        best = Some((d, *k));
                    }
                }
            }
        }
    }
    best.map(|(_, k)| k)
}

/// The direction of the core line of `c` nearest `at` within `reach`.
fn nearest_direction(c: &ecad_model::Cable, idx: &PageIndex<'_>, at: Pt, reach: f64) -> Option<Pt> {
    let mut best: Option<(f64, Pt)> = None;
    for m in &c.cores {
        for (_, prim) in idx.route_items(m.position) {
            for (a, b) in segments(prim) {
                let p = ecad_model::geometry::geom::nearest_on_segment(at, a, b);
                let d = p.dist(at);
                let len = a.dist(b);
                if d <= reach && len > 0.0 && best.is_none_or(|(e, _)| d < e) {
                    best = Some((d, Pt::new((b.x - a.x) / len, (b.y - a.y) / len)));
                }
            }
        }
    }
    best.map(|(_, u)| u)
}

/// The straight segments of a core line's primitive.
fn segments(prim: &Primitive) -> Vec<(Pt, Pt)> {
    match prim {
        Primitive::Line { a, b } => vec![(*a, *b)],
        Primitive::Polyline { vertices, .. } => vertices.windows(2).filter_map(|w| Some((*w.first()?, *w.get(1)?))).collect(),
        _ => Vec::new(),
    }
}

/// The marks on `page`: each `cable-mark` representation's cable, symbol placement and definition.
fn marks_on(doc: &Document, page: PageId) -> Vec<(CableId, &SymbolInstance)> {
    doc.representations_on(page)
        .filter(|(_, r)| r.role == Role::CableMark)
        .filter_map(|(_, r)| {
            let Subject::Cable(k) = r.subject else { return None };
            let item = doc.items().get(r.items.first()?)?;
            match &item.kind {
                ItemKind::Symbol(s) => Some((k, s)),
                ItemKind::Primitive(_) => None,
            }
        })
        .collect()
}

/// Whether the definition `s` shows is the twist (the mark under which the cores cross).
fn is_twist(doc: &Document, s: &SymbolInstance) -> bool {
    doc.definitions().get(&s.definition).and_then(crate::symbols::catalogue::of_definition).is_some_and(|x| x.key == StarterKey::Twist)
}

/// The pieces each core line under a twist mark on `page` is drawn as: the line with the part inside the mark's
/// extent taken out. Only the lines that are cut are listed; each keeps its stored geometry.
pub fn breaks(doc: &Document, page: PageId) -> BTreeMap<ItemId, Vec<Vec<Pt>>> {
    let mut out: BTreeMap<ItemId, Vec<Vec<Pt>>> = BTreeMap::new();
    let marks: Vec<(CableId, &SymbolInstance)> = marks_on(doc, page).into_iter().filter(|(_, s)| is_twist(doc, s)).collect();
    if marks.is_empty() {
        return out;
    }
    let idx = PageIndex::new(doc, page);
    for (k, s) in marks {
        let Some(def) = doc.definitions().get(&s.definition) else { continue };
        let Some((lo, hi)) = extent(&def.graphics) else { continue };
        let lo = Pt::new(lo.x - BREAK_MARGIN, lo.y);
        let hi = Pt::new(hi.x + BREAK_MARGIN, hi.y);
        let Some(c) = doc.cables().get(&k) else { continue };
        for m in &c.cores {
            for (item, prim) in idx.route_items(m.position) {
                let pieces = out.get(item).cloned().unwrap_or_else(|| match prim {
                    Primitive::Line { a, b } => vec![vec![*a, *b]],
                    Primitive::Polyline { vertices, .. } => vec![vertices.clone()],
                    _ => Vec::new(),
                });
                let cut: Vec<Vec<Pt>> = pieces.iter().flat_map(|p| cut_out(p, &s.placement, lo, hi)).collect();
                if cut != pieces {
                    out.insert(*item, cut);
                }
            }
        }
    }
    out
}

/// Half the screen symbol's oval along its width, in the symbol's frame.
const OVAL_HALF_WIDTH: f64 = 4.0;
/// How far the drain line stands out from the outer oval before it runs along the cable, millimetres on paper.
const DRAIN_OUT: f64 = 5.0;
/// Screen marks of one cable whose places along the cores differ by less than this share an end, millimetres on paper.
const SAME_END: f64 = 3.0;

/// The lines that tie one cable's screen marks together: at each end the ovals of its pairs are joined by a line, and
/// a grey drain line runs from the outer oval of one end out and along the cable to the outer oval of the other end
/// (with one end marked, a stub out from it). Computed each time the page is drawn; nothing is stored, so the end
/// that is earthed is not known: the drain joins both marked ends, or stands out from the one marked.
pub(crate) fn screen_joins(doc: &Document, idx: &PageIndex<'_>, cable: CableId, k: f64) -> Vec<crate::cables::layout::Part> {
    use crate::cables::layout::{Part, Role as PartRole, Shape, Weight};
    // Each screen mark: its place, the way across the cores, and the two ends of its oval.
    struct Oval {
        along: f64,
        across: f64,
        left: Pt,
        right: Pt,
    }
    let mut ovals: Vec<Oval> = Vec::new();
    let mut axis: Option<(Pt, Pt)> = None;
    for (_, r) in idx.cable_reps(cable) {
        if r.role != Role::CableMark {
            continue;
        }
        let Some(item) = r.items.first().and_then(|i| doc.items().get(i)) else { continue };
        let ItemKind::Symbol(s) = &item.kind else { continue };
        if !doc.definitions().get(&s.definition).and_then(crate::symbols::catalogue::of_definition).is_some_and(|x| x.key == StarterKey::Screen) {
            continue;
        }
        let pl = &s.placement;
        let (o, x, y) = (pl.origin, pl.apply(Pt::new(1.0, 0.0)), pl.apply(Pt::new(0.0, 1.0)));
        let unit = |p: Pt| {
            let (dx, dy) = (p.x - o.x, p.y - o.y);
            let l = dx.hypot(dy);
            (l.is_finite() && l > 0.0).then(|| Pt::new(dx / l, dy / l))
        };
        let (Some(across), Some(along)) = (unit(x), unit(y)) else { continue };
        let (across, along) = *axis.get_or_insert((across, along));
        let (left, right) = (pl.apply(Pt::new(-OVAL_HALF_WIDTH, 0.0)), pl.apply(Pt::new(OVAL_HALF_WIDTH, 0.0)));
        ovals.push(Oval { along: o.x * along.x + o.y * along.y, across: o.x * across.x + o.y * across.y, left, right });
    }
    let Some((across, along)) = axis else { return Vec::new() };
    let _ = along;
    ovals.sort_by(|a, b| a.along.total_cmp(&b.along).then(a.across.total_cmp(&b.across)));
    let mut ends: Vec<Vec<Oval>> = Vec::new();
    for o in ovals {
        match ends.last_mut() {
            Some(e) if e.first().is_some_and(|f| (o.along - f.along).abs() <= SAME_END * k) => e.push(o),
            _ => ends.push(vec![o]),
        }
    }
    let part = |role: PartRole, points: Vec<Pt>, color: Option<u8>| {
        let mut p = Part::new(role, Shape::Path { points, closed: false }, Weight::Wire);
        p.color = color;
        p
    };
    let mut out = Vec::new();
    let mut outer: Vec<Pt> = Vec::new();
    for e in &mut ends {
        e.sort_by(|a, b| a.across.total_cmp(&b.across));
        for w in e.windows(2) {
            if let [a, b] = w
                && a.right.dist(b.left) > 0.5 * k
            {
                out.push(part(PartRole::ScreenLink, vec![a.right, b.left], None));
            }
        }
        if let Some(first) = e.first() {
            outer.push(first.left);
        }
    }
    let stand = |p: Pt, d: f64| Pt::new(p.x - across.x * d, p.y - across.y * d);
    let drain = match outer.as_slice() {
        [] => Vec::new(),
        [a] => vec![*a, stand(*a, DRAIN_OUT * k)],
        [a, .., b] => {
            let pos = |p: Pt| p.x * across.x + p.y * across.y;
            let to = pos(*a).min(pos(*b)) - DRAIN_OUT * k;
            let shift = |p: Pt| stand(p, pos(p) - to);
            vec![*a, shift(*a), shift(*b), *b]
        }
    };
    if drain.len() >= 2 {
        for dash in crate::cables::marks::dashes(&drain, 0.8 * k, 0.5 * k) {
            out.push(part(PartRole::ScreenLink, dash, Some(crate::cables::marks::DRAIN_ACI)));
        }
    }
    out
}

/// The bounding box of a symbol's drawing in its own frame.
fn extent(graphics: &[Primitive]) -> Option<(Pt, Pt)> {
    ecad_model::geometry::geom::extents(graphics)
}

/// A point of the page in the frame of placement `pl`.
fn to_local(pl: &Placement, p: Pt) -> Pt {
    let (s, c) = pl.rotation.sin_cos();
    let (dx, dy) = (p.x - pl.origin.x, p.y - pl.origin.y);
    let (x, y) = ((c * dx + s * dy) / pl.scale, (-s * dx + c * dy) / pl.scale);
    Pt::new(if pl.mirror { -x } else { x }, y)
}

/// Polyline `line` with the part inside the box `lo`–`hi` of placement `pl`'s frame taken out: the pieces left.
fn cut_out(line: &[Pt], pl: &Placement, lo: Pt, hi: Pt) -> Vec<Vec<Pt>> {
    let mut pieces: Vec<Vec<Pt>> = Vec::new();
    let mut current: Vec<Pt> = Vec::new();
    for w in line.windows(2) {
        let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else { continue };
        let (la, lb) = (to_local(pl, a), to_local(pl, b));
        let at = |t: f64| Pt::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        match inside(la, lb, lo, hi) {
            None => {
                if current.is_empty() {
                    current.push(a);
                }
                current.push(b);
            }
            Some((t0, t1)) => {
                if t0 > 0.0 {
                    if current.is_empty() {
                        current.push(a);
                    }
                    current.push(at(t0));
                }
                if current.len() > 1 {
                    pieces.push(std::mem::take(&mut current));
                }
                current.clear();
                if t1 < 1.0 {
                    current.push(at(t1));
                    current.push(b);
                }
            }
        }
    }
    if current.len() > 1 {
        pieces.push(current);
    }
    pieces
}

/// The part (from `t0` to `t1` along it) of segment `a`–`b` inside the box `lo`–`hi`, if any (Liang–Barsky).
fn inside(a: Pt, b: Pt, lo: Pt, hi: Pt) -> Option<(f64, f64)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-dx, a.x - lo.x), (dx, hi.x - a.x), (-dy, a.y - lo.y), (dy, hi.y - a.y)] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            t0 = t0.max(r);
        } else {
            t1 = t1.min(r);
        }
        if t0 > t1 {
            return None;
        }
    }
    (t1 - t0 > 1e-9).then_some((t0, t1))
}

// ---------------------------------------------------------------------------------------------
// The command

/// Draws a cable mark (a twist or a screen) on two of a cable's cores. The cores, their nets and the wire list stay as
/// they are.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablemarkParams {
    /// The cable: an ID or a tag (`-W70`); default: the cable whose core is drawn nearest `at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// `twist` (the cores cross) or `screen` (a ring round them).
    pub symbol: MarkSymbol,
    /// Where on the cores: between the two it sits on.
    #[schemars(with = "[f64; 2]")]
    pub at: Point,
    /// The cores' direction there: 0 runs up the page, 90 across; default: the nearest core line's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degrees: Option<f64>,
}

/// The mark drawn and the cores it sits on.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct CablemarkReply {
    /// The mark (its representation).
    pub representation: String,
    /// The labels of the two cores it sits on, as the cable lists them (`1`, `BK`); empty for a core with none.
    pub cores: Vec<String>,
}
impl Reply for CablemarkReply {}

/// `cablemark`: a twist or a screen on two of a cable's cores.
pub enum Cablemark {}
impl Request for Cablemark {
    const ID: &'static str = "cablemark";
    type Params = CablemarkParams;
    type Reply = CablemarkReply;
}

impl Generic for Cablemark {
    const TITLE: &'static str = "Cable Mark";
    const ACCESS: Access = Access::Edits;

    fn run(p: CablemarkParams, cx: &mut Cx<'_>) -> Result<Outcome<CablemarkReply>, CmdError> {
        let page = cx.page.ok_or(CmdError::refused("Open a page first."))?;
        if p.degrees.is_some_and(|d| !d.is_finite()) {
            return Err(CmdError::input("`degrees` must be a number"));
        }
        let k = match p.cable.as_deref() {
            Some(t) => crate::cables::commands::cables::cable_named(cx.doc, t)?,
            None => cable_near(cx.doc, page, p.at.0).ok_or(CmdError::refused("No cable core is drawn there. Click between two cores of a cable."))?,
        };
        let f = fit(cx.doc, page, k, p.at.0, p.degrees, cx.tolerance)?;
        let starter: &Starter = crate::symbols::catalogue::starter(p.symbol.key());
        let mut ops = Vec::new();
        let def = crate::terminal_strips::commands::terminal_strips::definition_for(cx.doc, cx.ids, starter, &mut ops)?;
        let (item, rep): (ItemId, RepresentationId) = (cx.ids.fresh(), cx.ids.fresh());
        ops.push(Op::AddItem {
            id: item,
            item: Item { page, style: cx.plain.clone(), kind: ItemKind::Symbol(SymbolInstance { definition: def, placement: f.placement }) },
        });
        ops.push(Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(k),
                page,
                form: Form::Symbol,
                role: Role::CableMark,
                items: vec![item],
                connection_points: BTreeMap::new(),
            },
        });
        let c = cx.doc.cables().get(&k);
        let cores = f
            .cores
            .iter()
            .map(|w| {
                c.and_then(|c| c.cores.iter().find(|m| key(m.position) == key(*w)))
                    .and_then(|m| m.label.as_ref())
                    .map(ToString::to_string)
                    .unwrap_or_default()
            })
            .collect();
        let label = match p.symbol {
            MarkSymbol::Twist => "Twisted pair mark",
            MarkSymbol::Screen => "Screen mark",
        };
        Ok(Outcome::edit(label, ops, CablemarkReply { representation: rep.hex(), cores }))
    }
}
