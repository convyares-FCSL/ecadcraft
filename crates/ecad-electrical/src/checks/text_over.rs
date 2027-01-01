//! Text that prints over something else of a drawn page, or past its frame.
//!
//! # Semantics
//! - The texts and their boxes are the page's own ([`printed_texts`]), so a row is about what is seen, printed and in the PDF.
//! - A box counts as over another, or over a line, where it reaches further into it than [`TOUCH_MM`]: letters that touch
//!   can still be read.
//! - One row for each text that has to move: the one over the most others first, with all it is over. Two texts over each
//!   other are one row.
//! - What is drawn as one block (a contact table, a PLC slot's frame, one cable's marks) is not held against itself, and a label
//!   on its own wire is not over it.
//! - A symbol is the box its lines fill. A device's texts are not over its own symbols, and what a person typed is not held against
//!   symbols or the frame: they put it there.
//! - The boxes are filed by cells, so each is held against what is near it and not against the whole page.
//!
//! This module reads the document; it changes nothing.

use ecad_model::geometry::geom::crosses_box;

use super::places::{NetNames, conductor_sentence};
use super::*;
use crate::pages::printed_texts::{self, Of, TextBox};
use crate::wires::label_grid::{Bbox, Grid, grown};

/// How far a text reaches into another, or over a line, before it is a row, millimetres.
const TOUCH_MM: f64 = 0.3;
/// The most things one row names; the others are counted.
const NAMED: usize = 3;
/// The most meetings read on one page: a damaged file with thousands of texts on one spot stays bounded.
const MOST_MEETINGS: usize = 100_000;

/// What a text is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Under {
    Text(usize),
    Wire(WireId),
    /// A line that is no wire yet: it joins nothing.
    Route(RouteId),
    Arrow(ecad_model::AidId),
    Symbol(ecad_model::RepresentationId),
    Frame,
}

/// A line drawn on the page: of a wire's route, or of an arrow.
struct Line {
    rep: ecad_model::RepresentationId,
    of: Under,
    ends: (Pt, Pt),
}

/// Whether pages like `page` are read: drawn ones, not a report or a panel layout.
fn is_drawn(doc: &Document, page: PageId) -> bool {
    let panel = |p: &ecad_model::Page| matches!(p.kind, ecad_model::PageKind::PanelLayout { .. });
    doc.pages().get(&page).is_some_and(|p| !panel(p)) && crate::pages::generated::kind_of(doc, page).is_none()
}

/// The rows of `page`.
pub(crate) fn on_page(doc: &Document, page: PageId, m: &dyn Look) -> Vec<Check> {
    if !is_drawn(doc, page) {
        return Vec::new();
    }
    let texts = printed_texts::on_page(doc, page, m);
    let mm = ecad_model::document::sheet::Grid::of(doc, page).k;
    let mut pairs = pairs(&texts, &lines_on(doc, page), TOUCH_MM * mm);
    pairs.extend(on_symbols_or_past_the_frame(doc, page, &texts, TOUCH_MM * mm));
    let names = NetNames::default();
    rows_of(texts.len(), pairs).into_iter().filter_map(|(i, under)| row(doc, page, &names, &texts, i, &under)).collect()
}

/// The wires and the arrows of `page`.
fn lines_on(doc: &Document, page: PageId) -> Vec<Line> {
    let wires_of = wires::routes::LineWires::new(doc);
    let mut out = Vec::new();
    for (rep, r) in doc.representations_on(page) {
        match r.subject {
            Subject::Route(id) => {
                let Some(route) = doc.routes().get(&id) else { continue };
                let of = wires_of.wire(id).map_or(Under::Route(id), Under::Wire);
                out.extend(route.points.windows(2).filter_map(|p| Some(Line { rep, of, ends: (*p.first()?, *p.get(1)?) })));
            }
            Subject::Aid(a) => {
                let Some((def, pl)) = crate::devices::tags::rep_definition(doc, r) else { continue };
                let drawn = crate::devices::texts::drawn_lines(def.graphics.iter().map(|g| &g.shape), |p| pl.apply(p));
                out.extend(drawn.into_iter().map(|ends| Line { rep, of: Under::Arrow(a), ends }));
            }
            _ => {}
        }
    }
    out.retain(|l| l.ends.0.is_finite() && l.ends.1.is_finite());
    out
}

/// Whether two texts are parts of one block, laid out together.
fn one_block(a: Of, b: Of) -> bool {
    match (a, b) {
        (Of::Part(a, _), Of::Part(b, _)) => a == b,
        (Of::Cable(a, _), Of::Cable(b, _)) => a == b,
        (Of::Drafted(a, _), Of::Drafted(b, _)) => a == b,
        _ => false,
    }
}

/// Every text and what it is over, with where they meet; two texts once.
fn pairs(texts: &[TextBox], lines: &[Line], touch: f64) -> Vec<(usize, Under, Pt)> {
    let mut boxes: Grid<usize> = Grid::default();
    texts.iter().enumerate().for_each(|(i, t)| boxes.insert(t.bx, i));
    let mut near: Grid<usize> = Grid::default();
    lines.iter().enumerate().for_each(|(i, l)| near.insert(crate::devices::text_place::around_line(l.ends.0, l.ends.1, 0.0), i));
    let mut out = Vec::new();
    for (i, t) in texts.iter().enumerate() {
        if out.len() >= MOST_MEETINGS {
            break;
        }
        for j in boxes.near(&t.bx).into_iter().copied().filter(|j| *j > i) {
            let Some(o) = texts.get(j).filter(|o| !one_block(t.of, o.of)) else { continue };
            if let Some(at) = shared(&t.bx, &o.bx, touch) {
                out.push((i, Under::Text(j), at));
            }
        }
        let inner = grown(&t.bx, -touch);
        let mut over = BTreeSet::new();
        for l in near.near(&t.bx).into_iter().filter_map(|k| lines.get(*k)) {
            let own = matches!(t.of, Of::Wire(rep, ..) if rep == l.rep);
            if !own && crosses_box(l.ends.0, l.ends.1, inner.0, inner.1) && over.insert(l.of) {
                out.push((i, l.of, Pt::new((t.bx.0.x + t.bx.1.x) / 2.0, (t.bx.0.y + t.bx.1.y) / 2.0)));
            }
        }
    }
    out
}

/// The texts over a symbol that is not their own device's, and those past the frame.
fn on_symbols_or_past_the_frame(doc: &Document, page: PageId, texts: &[TextBox], touch: f64) -> Vec<(usize, Under, Pt)> {
    let device = |rep: ecad_model::RepresentationId| match doc.representations().get(&rep).map(|r| r.subject) {
        Some(Subject::Device(c)) => Some(c),
        _ => None,
    };
    let mut symbols: Grid<(ecad_model::RepresentationId, Bbox)> = Grid::default();
    for (rep, r) in doc.representations_on(page).filter(|(_, r)| r.form == ecad_model::Form::Symbol) {
        if let Some(b) = crate::wires::placing::drawn_box(doc, r).filter(|b| b.0.is_finite() && b.1.is_finite()) {
            symbols.insert(b, (rep, b));
        }
    }
    let sheet = ecad_model::document::sheet::Grid::of(doc, page);
    let (left, bottom) = (sheet.frame_left(), sheet.frame_bottom());
    let frame = (Pt::new(left, bottom), Pt::new(left + sheet.area_width(), sheet.frame_top()));
    let mut out = Vec::new();
    for (i, t) in texts.iter().enumerate() {
        let of = match t.of {
            Of::Drafted(..) => continue,
            Of::BoxLabel(rep) | Of::Symbol(rep, _) | Of::Part(rep, _) | Of::Wire(rep, ..) => Some(rep),
            Of::Cable(..) => None,
        };
        if out.len() >= MOST_MEETINGS {
            break;
        }
        for (rep, b) in symbols.near(&t.bx) {
            let own = of.is_some_and(|o| o == *rep || (device(o).is_some() && device(o) == device(*rep)));
            if let Some(at) = shared(&t.bx, b, touch).filter(|_| !own) {
                out.push((i, Under::Symbol(*rep), at));
            }
        }
        let inner = grown(&t.bx, -touch);
        if inner.0.x < frame.0.x || inner.0.y < frame.0.y || inner.1.x > frame.1.x || inner.1.y > frame.1.y {
            out.push((i, Under::Frame, Pt::new((t.bx.0.x + t.bx.1.x) / 2.0, (t.bx.0.y + t.bx.1.y) / 2.0)));
        }
    }
    out
}

/// The middle of what two boxes share, when that is more than `touch` both ways.
fn shared(a: &Bbox, b: &Bbox, touch: f64) -> Option<Pt> {
    #[cfg(feature = "test-counts")]
    crate::dev::count_box();
    let (x0, x1) = (a.0.x.max(b.0.x), a.1.x.min(b.1.x));
    let (y0, y1) = (a.0.y.max(b.0.y), a.1.y.min(b.1.y));
    (x1 - x0 > touch && y1 - y0 > touch).then(|| Pt::new((x0 + x1) / 2.0, (y0 + y1) / 2.0))
}

/// Each text that has a row, with what it is over: the one over the most first, the later of two alike.
fn rows_of(n: usize, pairs: Vec<(usize, Under, Pt)>) -> Vec<(usize, Vec<(Under, Pt)>)> {
    let mut over: Vec<Vec<(Under, Pt)>> = vec![Vec::new(); n];
    for (i, under, at) in pairs {
        if let Some(v) = over.get_mut(i) {
            v.push((under, at));
        }
        if let Under::Text(j) = under
            && let Some(v) = over.get_mut(j)
        {
            v.push((Under::Text(i), at));
        }
    }
    let mut order: Vec<usize> = (0..n).filter(|i| over.get(*i).is_some_and(|v| !v.is_empty())).collect();
    order.sort_by_key(|i| (std::cmp::Reverse(over.get(*i).map_or(0, Vec::len)), std::cmp::Reverse(*i)));
    let mut said: BTreeSet<usize> = BTreeSet::new();
    let mut out = Vec::new();
    for i in order {
        let mut mine = over.get_mut(i).map(std::mem::take).unwrap_or_default();
        mine.retain(|(u, _)| !matches!(u, Under::Text(j) if said.contains(j)));
        if !mine.is_empty() {
            said.insert(i);
            out.push((i, mine));
        }
    }
    out
}

/// The object text `of` belongs to, and what tells it from the object's other texts.
fn object_of(doc: &Document, of: Of) -> (Object, String) {
    let of_rep = |rep: ecad_model::RepresentationId| match doc.representations().get(&rep).map(|r| r.subject) {
        Some(Subject::Device(c)) => Object::Device(c),
        Some(Subject::Aid(a)) => Object::Aid(a),
        Some(Subject::Cable(k)) => Object::Cable(k),
        _ => Object::None,
    };
    match of {
        Of::BoxLabel(rep) => (of_rep(rep), rep.hex()),
        Of::Drafted(item, line) => (Object::None, format!("{} {line}", item.hex())),
        Of::Symbol(rep, x) => (of_rep(rep), format!("{} {x:?}", rep.hex())),
        Of::Part(rep, n) => (of_rep(rep), format!("{} {n}", rep.hex())),
        Of::Cable(k, n) => (Object::Cable(k), n.to_string()),
        Of::Wire(rep, w, n) => (Object::Wire(w), format!("{} {}", rep.hex(), n.unwrap_or_default())),
    }
}

/// The row of text `i`, over `under`.
fn row(doc: &Document, page: PageId, names: &NetNames, texts: &[TextBox], i: usize, under: &[(Under, Pt)]) -> Option<Check> {
    let t = texts.get(i)?;
    let (object, which) = object_of(doc, t.of);
    let name = |u: &Under| match u {
        Under::Text(j) => {
            let o = texts.get(*j)?;
            Some(Sentence::subject(Fill::names(object_of(doc, o.of).0.about(), o.text.clone())))
        }
        Under::Wire(w) => {
            let wire = Fill::name(About::Wire(*w), conductor_sentence(doc, names, *w));
            Some(Sentence::new("the wire {wire}").with("wire", wire))
        }
        Under::Route(_) => Some(Sentence::new("a wire")),
        Under::Arrow(a) => {
            let arrow = crate::continuations::display_name(doc, *a);
            Some(Sentence::new("the arrow {name}").with("name", Fill::name(About::Aid(*a), arrow)))
        }
        Under::Symbol(rep) => match doc.representations().get(rep)?.subject {
            Subject::Device(c) => {
                Some(Sentence::new("the symbol {tag}").with("tag", Fill::name(About::Device(c), crate::devices::tags::tag_words(doc, c))))
            }
            Subject::Aid(a) => {
                let arrow = crate::continuations::display_name(doc, a);
                Some(Sentence::new("the arrow {name}").with("name", Fill::name(About::Aid(a), arrow)))
            }
            _ => Some(Sentence::new("a symbol")),
        },
        Under::Frame => Some(Sentence::new("the edge of the frame")),
    };
    // Two wires of one net read alike: said once.
    let mut read = BTreeSet::new();
    let mut things: Vec<Sentence> = under.iter().filter_map(|(u, _)| name(u)).filter(|s| read.insert(s.english())).collect();
    let more = things.len().saturating_sub(NAMED);
    things.truncate(NAMED);
    let said = if more == 0 {
        Sentence::new("{text} prints over {things}")
    } else {
        Sentence::new("{text} prints over {things} and {n} more").with("n", more)
    };
    Some(Check {
        kind: Kind::TextOver,
        page: Some(page),
        at: under.first().map(|(_, at)| *at),
        object,
        said: said.with("text", Fill::own(t.text.clone())).with("things", Fill::Saids(things)).also(which),
        fix: None,
    })
}
