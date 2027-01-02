//! What is hard to read on a drawn page: labels on wires, symbols and other labels, and wires that run where they should not.
//! Counted for tests, behind the `test-support` cargo feature; never part of a release or the desktop app.
//!
//! # Semantics
//! - A label is any text drawn on the page but the frame's. A wire's own label may lie on its own line, a device's texts on
//!   the device's own symbols. A text a person drafted is not counted for where it is, only for what lies on it.
//! - A wire is counted once for each symbol it runs through and does not end on, once for each line it lies along or runs
//!   beside closer than [`APART_MM`], once when a clear run between its ends has fewer corners, and once for each jog.
//! - The work follows what is near each label and line.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::wires::label_grid::{Bbox, Grid, grown};
use ecad_electrical::wires::labels::label_box;
use ecad_electrical::wires::router::{self, Obstacles};
use ecad_model::{DeviceId, Document, PageId, Pt, RepresentationId, RouteId, Subject};

use crate::access::PagesRef;
use crate::project::{Mapped, Project};

/// The least two wires side by side are apart, and the shortest a middle leg is, millimetres.
pub const APART_MM: f64 = 2.5;
/// Boxes that share less than this, millimetres, only touch.
const HAIR: f64 = 0.1;
/// The same for a text at a fixed place: from there Checks lists it.
const FIXED_HAIR: f64 = 0.3;
const EPS: f64 = 1e-6;

/// What is wrong at one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    LabelOnWire,
    LabelOnSymbol,
    LabelOnLabel,
    LabelOutside,
    WireThroughSymbol,
    WireAlongWire,
    WireBesideWire,
    WireBend,
    WireJog,
}

impl Fault {
    pub const ALL: [Fault; 9] = [
        Fault::LabelOnWire,
        Fault::LabelOnSymbol,
        Fault::LabelOnLabel,
        Fault::LabelOutside,
        Fault::WireThroughSymbol,
        Fault::WireAlongWire,
        Fault::WireBesideWire,
        Fault::WireBend,
        Fault::WireJog,
    ];

    pub fn is_label(self) -> bool {
        matches!(self, Fault::LabelOnWire | Fault::LabelOnSymbol | Fault::LabelOnLabel | Fault::LabelOutside)
    }
}

/// A fault, where it is and what it is of.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub fault: Fault,
    pub at: Pt,
    pub what: String,
    /// The text whose place it is, and the text it lies on: of a label's faults only.
    pub texts: Vec<String>,
    pub whose: Whose,
}

/// Who says where a label stands: ECAD, which looks for room for it, or its fixed place beside its symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Whose {
    /// A wire's number, size and colour, a cable's texts, a line.
    Ecad,
    /// A symbol's own text, a reference arrow's, a contact table's.
    Fixed,
}

/// How many of each fault `found` holds, in the order of [`Fault::ALL`].
pub fn counts(found: &[Found]) -> [usize; 9] {
    Fault::ALL.map(|f| found.iter().filter(|x| x.fault == f).count())
}

/// Whose a label is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Of {
    Line(RouteId),
    Symbol(RepresentationId, Option<DeviceId>),
    Drafted,
    Other,
}

struct Label {
    text: String,
    bx: Bbox,
    of: Of,
    /// The label it is a part of: the lines of one tag block or one inline number do not cover each other.
    group: Option<(RepresentationId, u8)>,
}

impl Label {
    fn whose(&self) -> Whose {
        if matches!(self.of, Of::Symbol(..) | Of::Drafted) { Whose::Fixed } else { Whose::Ecad }
    }

    fn hair(&self) -> f64 {
        if self.whose() == Whose::Fixed { FIXED_HAIR } else { HAIR }
    }
}

fn device(doc: &Document, rep: RepresentationId) -> Option<DeviceId> {
    match doc.representations().get(&rep)?.subject {
        Subject::Device(d) => Some(d),
        _ => None,
    }
}

fn middle(b: &Bbox) -> Pt {
    Pt::new((b.0.x + b.1.x) / 2.0, (b.0.y + b.1.y) / 2.0)
}

fn share(a: &Bbox, b: &Bbox, hair: f64) -> bool {
    a.1.x.min(b.1.x) - a.0.x.max(b.0.x) > hair && a.1.y.min(b.1.y) - a.0.y.max(b.0.y) > hair
}

fn box_of(a: Pt, b: Pt) -> Bbox {
    (Pt::new(a.x.min(b.x), a.y.min(b.y)), Pt::new(a.x.max(b.x), a.y.max(b.y)))
}

/// Whether `a`-`b` runs through the inside of box `b0`, more than touching it.
fn runs_over(b0: &Bbox, a: Pt, b: Pt, hair: f64) -> bool {
    let (lo, hi) = grown(b0, -hair);
    ecad_model::geometry::geom::crosses_box(a, b, lo, hi)
}

/// `guess`, the box the canvas takes text `t` to have, which it guesses the width of, with the width it has in `font`: a
/// level or upright line keeps the place it is written from.
pub fn in_its_font(font: &ecad_canvas::fonts::TextFont, t: &ecad_canvas::doc::Text, guess: Bbox) -> Bbox {
    use ecad_canvas::doc::HAlign;
    let (lo, hi) = guess;
    let upright = t.rotation.sin().abs() > 0.5;
    let guessed = if upright { hi.y - lo.y } else { hi.x - lo.x };
    let widest = t.value.lines().map(|line| ecad_canvas::fonts::text_width(font, line, t.height, t.width_factor)).fold(0.0, f64::max);
    let spare = guessed - widest;
    if spare <= 0.0 {
        return guess;
    }
    // How much of it comes off the end the text is written from.
    let from = match t.halign {
        HAlign::Left => 0.0,
        HAlign::Right => spare,
        HAlign::Center | HAlign::Middle => spare / 2.0,
        HAlign::Aligned | HAlign::Fit => return guess,
    };
    if upright {
        (Pt::new(lo.x, lo.y + from), Pt::new(hi.x, hi.y - (spare - from)))
    } else {
        (Pt::new(lo.x + from, lo.y), Pt::new(hi.x - (spare - from), hi.y))
    }
}

/// The labels drawn on `page`.
fn labels(p: &Project, pages: &PagesRef<'_>, page: PageId) -> Vec<Label> {
    let doc = p.ledger.document();
    let (Some(d), Some(view)) = (pages.drawing_of(p, page), p.pages.get(&page)) else { return Vec::new() };
    let mut out: Vec<Label> = crate::wires::draw::labels_on_page(doc, page)
        .iter()
        .filter_map(|l| {
            let Subject::Route(r) = doc.representations().get(&l.rep)?.subject else { return None };
            Some(Label { text: l.text.clone(), bx: label_box(l), of: Of::Line(r), group: None })
        })
        .collect();
    let symbol = |rep: RepresentationId| Of::Symbol(rep, device(doc, rep));
    for e in pages.entities_of(p, page) {
        if e.common.layer == ecad_electrical::wires::LABEL_LAYER {
            continue;
        }
        let Some(t) = e.kind.text() else { continue };
        let (of, group) = match view.map.get(e.handle) {
            Some(Mapped::Tag(rep)) => {
                let block = view.map.tag_text_of(e.handle).is_some_and(|(_, of)| of.in_tag_block());
                (symbol(rep), block.then_some((rep, 0)))
            }
            Some(Mapped::DeviceReference(rep)) => (symbol(rep), Some((rep, 1))),
            Some(Mapped::EndName(r) | Mapped::WireOrder(r)) => (Of::Line(r), None),
            Some(Mapped::Item(_)) => (Of::Drafted, None),
            _ => (Of::Other, None),
        };
        let font = ecad_canvas::fonts::TextFont::resolve(d.text_style(&t.style).map_or("", |s| s.font.as_str()));
        let b = ecad_canvas::doc::entity_bounds(&d, &e, 0);
        let bx = in_its_font(&font, t, (Pt::new(b.min.x, b.min.y), Pt::new(b.max.x, b.max.y)));
        out.push(Label { text: t.value.clone(), bx, of, group });
    }
    out.retain(|l| l.bx.0.is_finite() && l.bx.1.is_finite() && !l.text.trim().is_empty());
    out
}

/// What is hard to read on `page`, which is the page on screen.
pub fn faults_on(p: &Project, pages: &PagesRef<'_>, page: PageId) -> Vec<Found> {
    let doc = p.ledger.document();
    let labels = labels(p, pages, page);
    let mut symbols: Vec<(RepresentationId, Bbox)> = Vec::new();
    for (rep, r) in doc.representations_on(page).filter(|(_, r)| r.form == ecad_model::Form::Symbol) {
        if let Some(b) = ecad_electrical::wires::placing::drawn_box(doc, r) {
            symbols.push((rep, b));
        }
    }
    let mut out = label_faults(doc, page, &labels, &symbols);
    out.extend(wire_faults(doc, page, &symbols));
    out
}

fn label_faults(doc: &Document, page: PageId, labels: &[Label], symbols: &[(RepresentationId, Bbox)]) -> Vec<Found> {
    let mut out = Vec::new();
    let mut lines: Grid<(RouteId, Pt, Pt)> = Grid::default();
    for r in doc.routes_on(page) {
        for w in doc.routes().get(&r).into_iter().flat_map(|x| x.points.windows(2)) {
            lines.insert(box_of(w[0], w[1]), (r, w[0], w[1]));
        }
    }
    let mut boxes: Grid<(RepresentationId, Bbox)> = Grid::default();
    symbols.iter().for_each(|s| boxes.insert(s.1, *s));
    let mut texts: Grid<usize> = Grid::default();
    labels.iter().enumerate().for_each(|(i, l)| texts.insert(l.bx, i));
    let sheet = ecad_model::document::sheet::Grid::of(doc, page);
    let (left, bottom) = (sheet.frame_left(), sheet.frame_bottom());
    let frame = (Pt::new(left, bottom), Pt::new(left + sheet.area_width(), sheet.frame_top()));
    for (i, l) in labels.iter().enumerate() {
        let whose = l.whose();
        let hair = l.hair();
        let mut add = |fault, on: &str| {
            out.push(Found { fault, at: middle(&l.bx), what: format!("{:?}{on}", l.text), texts: vec![l.text.clone()], whose });
        };
        if l.of != Of::Drafted {
            let on: BTreeSet<RouteId> = lines
                .near(&l.bx)
                .into_iter()
                .filter(|(r, a, b)| l.of != Of::Line(*r) && runs_over(&l.bx, *a, *b, hair))
                .map(|(r, _, _)| *r)
                .collect();
            on.iter().for_each(|_| add(Fault::LabelOnWire, " on a wire"));
            for (rep, b) in boxes.near(&l.bx) {
                let own = matches!(l.of, Of::Symbol(x, d) if x == *rep || (d.is_some() && d == device(doc, *rep)));
                if !own && share(&l.bx, b, hair) {
                    add(Fault::LabelOnSymbol, " on a symbol");
                }
            }
            let b = grown(&l.bx, -hair);
            if b.0.x < frame.0.x || b.0.y < frame.0.y || b.1.x > frame.1.x || b.1.y > frame.1.y {
                add(Fault::LabelOutside, " past the frame");
            }
        }
        for k in texts.near(&l.bx).into_iter().copied().filter(|k| *k > i) {
            let Some(o) = labels.get(k) else { continue };
            let both_drafted = l.of == Of::Drafted && o.of == Of::Drafted;
            let both_fixed = l.whose() == Whose::Fixed && o.whose() == Whose::Fixed;
            if !both_drafted && (l.group.is_none() || l.group != o.group) && share(&l.bx, &o.bx, if both_fixed { FIXED_HAIR } else { HAIR }) {
                out.push(Found {
                    fault: Fault::LabelOnLabel,
                    at: middle(&l.bx),
                    what: format!("{:?} on {:?}", l.text, o.text),
                    texts: vec![l.text.clone(), o.text.clone()],
                    whose: if both_fixed { Whose::Fixed } else { Whose::Ecad },
                });
            }
        }
    }
    out
}

fn wire_faults(doc: &Document, page: PageId, symbols: &[(RepresentationId, Bbox)]) -> Vec<Found> {
    let mut out = Vec::new();
    let mut on_rep: BTreeMap<ecad_model::ConnectionPointId, RepresentationId> = BTreeMap::new();
    for (t, rep, _) in ecad_model::connectivity::derive::connection_point_positions(doc, page) {
        on_rep.entry(t).or_insert(rep);
    }
    let body = |t| on_rep.get(&t).and_then(|rep| symbols.iter().find(|(r, _)| r == rep)).map(|(_, b)| *b);
    let mut boxes: Grid<(RepresentationId, Bbox)> = Grid::default();
    symbols.iter().for_each(|s| boxes.insert(s.1, *s));
    let mut lines: Grid<(RouteId, Pt, Pt)> = Grid::default();
    let routes: Vec<(RouteId, &ecad_model::Route)> = doc.routes_on(page).filter_map(|r| Some((r, doc.routes().get(&r)?))).collect();
    for (r, x) in &routes {
        x.points.windows(2).for_each(|w| lines.insert(box_of(w[0], w[1]), (*r, w[0], w[1])));
    }
    for (r, x) in &routes {
        let path = router::simple(&x.points);
        let Some(at) = path.get(path.len() / 2).copied() else { continue };
        let mut add = |fault, at, what: &str| out.push(Found { fault, at, what: format!("a wire {what}"), texts: Vec::new(), whose: Whose::Ecad });
        let ends: Vec<RepresentationId> = x.ends.iter().filter_map(|e| on_rep.get(&e.point()?).copied()).collect();
        let (mut through, mut along, mut beside) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let mut near = Obstacles { scale: ecad_electrical::symbols::drawn_scale(doc), ..Obstacles::default() };
        for w in path.windows(2) {
            let (a, b) = (w[0], w[1]);
            for (rep, s) in boxes.near(&box_of(a, b)) {
                if !ends.contains(rep) && runs_over(s, a, b, HAIR) {
                    through.insert(*rep, middle(s));
                }
            }
            for (o, c, d) in lines.near(&grown(&box_of(a, b), APART_MM)).into_iter().filter(|(o, _, _)| o > r) {
                match router::apart(a, b, *c, *d) {
                    Some(gap) if gap < EPS => drop(along.insert(*o, a)),
                    Some(gap) if gap < APART_MM - EPS => drop(beside.insert(*o, a)),
                    _ => {}
                }
            }
        }
        through.values().for_each(|at| add(Fault::WireThroughSymbol, *at, "through a symbol"));
        along.values().for_each(|at| add(Fault::WireAlongWire, *at, "along a wire"));
        beside.iter().filter(|(o, _)| !along.contains_key(*o)).for_each(|(_, at)| add(Fault::WireBesideWire, *at, "close beside a wire"));
        for w in path.windows(4).filter(|w| w[1].dist(w[2]) < APART_MM - EPS) {
            add(Fault::WireJog, w[1], "with a jog");
        }
        // A run with fewer corners between the same ends, of a wire nothing lands on.
        if path.len() > 2 && doc.tees_of(*r).next().is_none() && router::orthogonal(&path) {
            let (from, to) = (path[0], path[path.len() - 1]);
            let round = grown(&box_of(from, to), 40.0);
            near.bodies.extend(boxes.near(&round).into_iter().map(|(_, b)| *b));
            for (_, a, b) in lines.near(&round).into_iter().filter(|(o, _, _)| o != r) {
                near.runs.push((*a, *b));
                near.vertices.extend([*a, *b]);
            }
            // Where it lands on a line, that line's corner there is no obstacle.
            near.vertices.retain(|v| v.dist(from) > EPS && v.dist(to) > EPS);
            let [start, end] = x.ends.map(|e| e.point().and_then(body));
            let run = router::corners(from, to, to, start, end, &near);
            let run: Vec<Pt> = std::iter::once(from).chain(run).chain(std::iter::once(to)).collect();
            // One that turns off another way at an end is no better: the end says where the wire comes from.
            let way =
                |p: Pt, q: Pt| ((q.x - p.x).signum() * f64::from((q.x - p.x).abs() > EPS), (q.y - p.y).signum() * f64::from((q.y - p.y).abs() > EPS));
            let ways = |p: &[Pt]| (way(p[0], p[1]), way(p[p.len() - 1], p[p.len() - 2]));
            if run.len() < path.len() && ways(&run) == ways(&path) && router::is_clear(&run, &near) {
                add(Fault::WireBend, at, "with a needless bend");
            }
        }
    }
    out
}
