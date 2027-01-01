//! The drilling drawing of a face, or of one fitted plate by itself: a panel layout page that dimensions its holes. It shows the
//! outline and what is drilled in it, so whoever drills reads every figure from the paper.
//!
//! # Semantics
//! - The holes are those of [`ecad_electrical::panel::holes`], each with a solid edge and a centre cross. Devices, rails, trunking and notes
//!   are left out; the dimensions drawn by hand stay.
//! - Every hole has its place across and up from the chosen corner, as running dimensions: one line along the edge at that corner for all
//!   places across, one for all places up, each from 0 to the face's far edge. Holes in one row or column share a figure.
//! - Figures that would touch stand apart, each with a line to its own place. An extension line stops at a hole it does not measure
//!   and goes on past it.
//! - A hole has its device's tag, or its note, and its size: in it where there is room, else close by it off its centre lines, else
//!   further off with a leader. The size is never left out.
//! - A device in the door or wall that nobody gave a hole is named under the drawing, and so is a fitted plate with holes of its own:
//!   those are drilled in the plate and are not on the drawing of the wall, which names the plate's own page when it has one.
//! - The drawing of a plate is as seen on the side the plate is on, its figures from the plate's own corner. Of the dimensions drawn by
//!   hand it has those with both ends on the plate.

use ecad_canvas::doc::{HAlign, VAlign};
use ecad_electrical::checks::Sentence;
use ecad_electrical::defaults::lines::Stroke;
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::panel::checks::RunName;
use ecad_electrical::panel::geometry::{Rect, item_rect};
use ecad_electrical::panel::holes::{Drilling, Hole, drilling as to_drill, drilling_of_plate, figure, spread};
use ecad_electrical::panel::labels::{Box2, apart, round_all};
use ecad_electrical::panel::layout::{HOLE_ROOM, drawing_area};
use ecad_electrical::panel::patch::Front;
use ecad_electrical::panel::{anchor_point, drilling_page_of, face_title};
use ecad_electrical::wires::label_grid::Grid;
use ecad_model::document::sheet::unit_scale;
use ecad_model::look::TextKind;
use ecad_model::objects::panel::{Anchor, Axis, Drilled, Face, FaceCorner, FacePt, View};
use ecad_model::{Document, EnclosureId, PageId, PanelItemId, PanelItemKind, Pt};

use super::clear::{self, Drawn};
use crate::styles::draw::DrawStyles;

use super::draw::{CONTINUOUS, PanelObject, PanelPart, Pen, Sheet, TICK, Tone, UPWARDS, Words, beside, faces, item, page_text};

/// How far off the face the line of the running dimensions is, and its figures, paper millimetres.
const LINE_OFF: f64 = 4.0;
const FIGURES_OFF: f64 = 8.5;
/// The least from one figure to the next, in text heights.
const FIGURES_APART: f64 = 1.5;
/// The tick of a running dimension, and the circle where it starts, paper millimetres.
const MARK: f64 = 1.0;
/// Places nearer each other than this, millimetres, share a figure.
const SAME: f64 = 0.05;
/// Most devices with no hole that are named, and most characters of a note that names a hole.
const MOST_NAMED: usize = 6;
const MOST_LETTERS: usize = 24;

/// The parts of page `page`, the drilling drawing of `of` of enclosure `e` from `corner`.
pub(super) fn drilling(doc: &Document, page: PageId, e: EnclosureId, sheet: &Sheet<'_>, of: Drilled, corner: FaceCorner) -> Drawn {
    let Sheet { l, draw, .. } = *sheet;
    let Some(enc) = doc.enclosures().get(&e) else { return Drawn::default() };
    let lang = Language::of(doc);
    let mut out = Vec::new();
    let (face, area, found) = match of {
        Drilled::Face(face) => {
            let Some(size) = enc.face(face) else { return Drawn::default() };
            faces(lang, e, enc, sheet, &mut out, None);
            (face, Rect { x0: 0.0, y0: 0.0, x1: size.width.0, y1: size.height.0 }, to_drill(doc, e, face))
        }
        Drilled::Plate(plate) => {
            let Some(it) = doc.panel_items().get(&plate) else { return Drawn::default() };
            let Some(r) = item_rect(&it.kind) else { return Drawn::default() };
            let mut pen = Pen { l, draw, on: View::Face(it.face), of: PanelObject::Item(plate), out: &mut out };
            pen.rect(&r, Stroke::Thin, CONTINUOUS, Tone::Ink);
            (it.face, r, drilling_of_plate(doc, plate))
        }
    };
    let mut outside: Vec<(Words, Box2, Box2)> = Vec::new();
    let mut boxes: Vec<Box2> = Vec::new();
    let mut inside: Vec<PanelPart> = Vec::new();
    for h in &found.holes {
        let of = match (h.item, h.device) {
            (Some(i), _) => PanelObject::Item(i),
            (None, Some((rep, _))) => PanelObject::Footprint(rep),
            (None, None) => continue,
        };
        let first = out.len();
        let mut pen = Pen { l, draw, on: View::Face(face), of, out: &mut out };
        pen.hole(h.at, &h.shape, CONTINUOUS);
        let parts = out.get(first..).unwrap_or(&[]);
        let Some((edge, cross)) = parts.split_first() else { continue };
        let Some(around) = clear::extent(edge) else { continue };
        let with_cross = round_all(parts.iter().filter_map(clear::extent)).unwrap_or(around);
        boxes.push(with_cross);
        let front = Front { outline: clear::pieces(edge), lines: cross.iter().flat_map(clear::pieces).collect(), taken: Vec::new() };
        let words = words(doc, of, face, h, front.outline.clone());
        let middle = Pt::new((around.0.x + around.1.x) / 2.0, (around.0.y + around.1.y) / 2.0);
        if !words.inside(&front, middle, &mut Pen { l, draw, on: View::Face(face), of, out: &mut inside }) {
            outside.push((words, around, with_cross));
        }
    }
    out.append(&mut inside);
    let on_it = |a: &Anchor| matches!(of, Drilled::Face(_)) || anchor_point(doc, enc, a).is_some_and(|(_, p)| area.holds(p, SAME));
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e && it.face == face) {
        if matches!(&it.kind, PanelItemKind::Dimension { a, b, .. } if on_it(a) && on_it(b)) {
            item(doc, enc, it, Default::default(), None, &mut Pen { l, draw, on: View::Face(face), of: PanelObject::Item(*id), out: &mut out });
        }
    }
    let mut pen = Pen { l, draw, on: View::Face(face), of: PanelObject::Face(e, face), out: &mut out };
    let mut at: Grid<Rect> = Grid::default();
    for h in &found.holes {
        let r = with_cross(h, &pen);
        if let Some(b) = l.box_on_page(face, &r) {
            at.insert(b, r);
        }
    }
    for axis in [Axis::Horizontal, Axis::Vertical] {
        running(&found.holes, &at, &area, corner, axis, &mut pen);
    }
    caption(doc, lang, &found, e, (of, face), &area, corner, &mut pen);
    let drafted = ecad_electrical::panel::notes::drafted_texts(doc, page);
    let mut taken = ecad_electrical::panel::labels::boxes_at(&boxes);
    let written = out.iter().filter(|p| p.text.is_some()).filter_map(|p| clear::box_of(p, draw));
    written.chain(drafted.iter().copied()).for_each(|b| taken.insert(b, b));
    let edge = l.shown_box(enc, face);
    outside.retain(|(words, around, with_cross)| {
        let Some(edge) = edge else { return true };
        let mut pen = Pen { l, draw, on: View::Face(face), of: words.of, out: &mut out };
        !close_by(words, *around, *with_cross, edge, &mut taken, &mut pen)
    });
    let outside = outside.into_iter().map(|(words, around, _)| (words, around)).collect();
    beside(doc, enc, l, draw, &boxes, &drafted, &[], outside, &mut Vec::new(), &mut out);
    clear::off_texts(out, &[], draw)
}

/// What the page of a fitted plate that is no longer there says; nothing on another page.
pub(super) fn plate_gone(doc: &Document, page: PageId, e: EnclosureId, draw: &DrawStyles) -> Drawn {
    let mut out = Vec::new();
    if doc.pages().get(&page).is_some_and(|p| p.kind.plate().is_some()) {
        let unit = unit_scale(doc.settings().length_unit);
        let (x0, y0, x1, y1) = drawing_area(doc, page);
        let at = Pt::new((x0 + x1) / 2.0 * unit, (y0 + y1) / 2.0 * unit);
        let words = Language::of(doc).said(&Sentence::new("The fitted plate this page showed is deleted"));
        page_text(&mut out, draw, PanelObject::Face(e, Face::Plate), at, &words, TextKind::Description, HAlign::Center, VAlign::Middle);
    }
    clear::off_texts(out, &[], draw)
}

/// What is written for hole `h`: its device's tag, else its note, over its size.
fn words(doc: &Document, of: PanelObject, face: Face, h: &Hole, rim: Vec<(Pt, Pt)>) -> Words {
    let size = (h.size_words(), TextKind::Description, Tone::Ink);
    let note = || {
        let note = doc.panel_items().get(&h.item?)?.note.as_ref()?.as_str();
        let short: String = note.chars().take(MOST_LETTERS).collect();
        Some((if short.len() < note.len() { format!("{}\u{2026}", short.trim_end()) } else { short }, TextKind::Description, Tone::Ink))
    };
    let tag = h.device.map(|(_, d)| (ecad_electrical::devices::tags::tag_words(doc, d), TextKind::PanelTag, Tone::Ink)).or_else(note);
    let (tag, under) = tag.map_or((size.clone(), None), |t| (t, Some(size)));
    Words { of, face, tag, under, whole: true, ring: false, rim }
}

/// Writes `words` by the hole `around`, over it or under it, right of its centre line or left, in the first of these places that is
/// clear of what is `taken`, but for the hole's own box `with_cross`, and within `edge`; `false` when none is.
fn close_by(words: &Words, around: Box2, with_cross: Box2, edge: Box2, taken: &mut Grid<Box2>, pen: &mut Pen<'_>) -> bool {
    let lines: Vec<&(String, TextKind, Tone)> = [Some(&words.tag), words.under.as_ref()].into_iter().flatten().collect();
    let height = |l: &(String, TextKind, Tone)| pen.draw.style(l.1).height;
    let h = height(&words.tag);
    let (off, gap) = (0.5 * h, 0.35 * h);
    let wide = lines.iter().map(|l| pen.wide(&l.0, l.1)).fold(0.0, f64::max);
    let high = lines.iter().map(|l| height(l)).sum::<f64>() + gap * (lines.len() - 1) as f64;
    let middle = (around.0.x + around.1.x) / 2.0;
    let places = [(true, true), (true, false), (false, true), (false, false)].map(|(over, right)| {
        let x = if right { middle + off } else { middle - off - wide };
        let y = if over { around.1.y + off } else { around.0.y - off - high };
        (right, (Pt::new(x, y), Pt::new(x + wide, y + high)))
    });
    let within = |b: &Box2| b.0.x > edge.0.x + off && b.0.y > edge.0.y + off && b.1.x < edge.1.x - off && b.1.y < edge.1.y - off;
    let Some((right, b)) = places.into_iter().find(|(_, b)| within(b) && !taken.any_near(b, |t| *t != with_cross && !apart(*b, *t))) else {
        return false;
    };
    taken.insert(b, b);
    let mut top = b.1.y;
    for line in lines {
        let (x, align) = if right { (b.0.x, HAlign::Left) } else { (b.1.x, HAlign::Right) };
        let high = pen.draw.style(line.1).height;
        pen.text_at(Pt::new(x, top - high / 2.0), &line.0, line.1, align, VAlign::Middle, 0.0, line.2);
        top -= high + gap;
    }
    true
}

/// The room hole `h` takes with its centre cross, face millimetres.
fn with_cross(h: &Hole, pen: &Pen<'_>) -> Rect {
    let r = Rect::centred(h.at, h.shape.extent());
    let tick = pen.on_face(TICK);
    Rect { x0: r.x0 - tick, y0: r.y0 - tick, x1: r.x1 + tick, y1: r.y1 + tick }
}

/// The running dimensions of `holes` along `axis`, from `corner` of `area` of the face; `at` is where the holes are.
fn running(holes: &[Hole], at: &Grid<Rect>, area: &Rect, corner: FaceCorner, axis: Axis, pen: &mut Pen<'_>) {
    let across = axis == Axis::Horizontal;
    let (long, deep) = if across { (area.width(), area.height()) } else { (area.height(), area.width()) };
    let (far, other) = if across { (corner.is_right(), corner.is_top()) } else { (corner.is_top(), corner.is_right()) };
    // `v` along the edge from the corner, `inward` from the edge into the face (less than 0: off it), as a point of the face.
    let point = |v: f64, inward: f64| {
        let (a, b) = (if far { long - v } else { v }, if other { deep - inward } else { inward });
        let (x, y) = if across { (a, b) } else { (b, a) };
        FacePt::new(area.x0 + x, area.y0 + y)
    };
    let own = |p: FacePt| {
        let (x, y) = (p.x.0 - area.x0, p.y.0 - area.y0);
        let (a, b) = if across { (x, y) } else { (y, x) };
        (if far { long - a } else { a }, if other { deep - b } else { b })
    };
    // Each place with how far into the face its extension line goes: to the furthest hole there.
    let mut places: Vec<(f64, f64)> = vec![(0.0, 0.0), (long, 0.0)];
    let tick = pen.on_face(TICK);
    places.extend(holes.iter().map(|h| {
        let (v, inward) = own(h.at);
        let e = h.shape.extent();
        (v, inward + if across { e.height.0 } else { e.width.0 } / 2.0 + tick)
    }));
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    places.dedup_by(|b, a| {
        let same = b.0 - a.0 < SAME;
        if same {
            a.1 = a.1.max(b.1);
        }
        same
    });
    let (line, mark, figures) = (pen.on_face(LINE_OFF), pen.on_face(MARK), pen.on_face(FIGURES_OFF));
    pen.line(point(0.0, -line), point(long, -line), Stroke::Fine, CONTINUOUS, Tone::Ink);
    let unit = pen.l.face(1.0);
    let apart = FIGURES_APART * pen.draw.style(TextKind::Description).height / unit;
    let values: Vec<f64> = places.iter().map(|p| p.0).collect();
    for ((v, inward), stands) in places.iter().copied().zip(spread(&values, apart, 0.0)) {
        for (from, to) in clear_of_holes(at, v, inward, &point, &own, pen) {
            pen.line(point(v, from), point(v, to), Stroke::Fine, CONTINUOUS, Tone::Ink2);
        }
        if v < SAME {
            pen.circle(point(v, -line), 2.0 * mark, Stroke::Fine, CONTINUOUS, Tone::Ink);
        } else {
            let c = point(v, -line);
            pen.line(FacePt::new(c.x.0 - mark, c.y.0 - mark), FacePt::new(c.x.0 + mark, c.y.0 + mark), Stroke::Fine, CONTINUOUS, Tone::Ink);
        }
        pen.line(point(v, -line - mark), point(stands, -figures + mark / 2.0), Stroke::Fine, CONTINUOUS, Tone::Ink2);
        let Some(p) = pen.l.view_to_page(pen.on, point(stands, -figures)) else { continue };
        // Away from the face: up or right of a line above or right of it, else down or left.
        let h = if other { HAlign::Left } else { HAlign::Right };
        pen.text_at(p, &figure(v), TextKind::Description, h, VAlign::Middle, if across { UPWARDS } else { 0.0 }, Tone::Ink);
    }
}

/// The pieces of the extension line at `v`, from just off the running dimensions' line to `inward` into the face, with none in a hole.
fn clear_of_holes(
    at: &Grid<Rect>, v: f64, inward: f64, point: &impl Fn(f64, f64) -> FacePt, own: &impl Fn(FacePt) -> (f64, f64), pen: &Pen<'_>,
) -> Vec<(f64, f64)> {
    let start = -pen.on_face(LINE_OFF);
    let (a, b) = (point(v, 0.0), point(v, inward));
    let along = Rect { x0: a.x.0.min(b.x.0), y0: a.y.0.min(b.y.0), x1: a.x.0.max(b.x.0), y1: a.y.0.max(b.y.0) };
    let Some(reach) = pen.l.view_box(pen.on, &along) else { return Vec::new() };
    let mut taken: Vec<(f64, f64)> = at
        .near(&reach)
        .into_iter()
        .filter_map(|r| {
            let (p, q) = (own(FacePt::new(r.x0, r.y0)), own(FacePt::new(r.x1, r.y1)));
            (v > p.0.min(q.0) && v < p.0.max(q.0)).then_some((p.1.min(q.1), p.1.max(q.1)))
        })
        .collect();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut from = start;
    for (lo, hi) in taken.into_iter().chain([(inward, inward)]) {
        let to = lo.min(inward);
        if to > from {
            out.push((from, to));
        }
        from = from.max(hi);
    }
    out
}

/// What is under what `of` on `face` is drawn as: its name and size, where the figures are measured from, the fitted plates with their
/// own holes, and the devices with no hole.
#[allow(clippy::too_many_arguments)]
fn caption(
    doc: &Document, lang: Language, found: &Drilling, e: EnclosureId, (of, face): (Drilled, Face), area: &Rect, corner: FaceCorner, pen: &mut Pen<'_>,
) {
    let size = format!("{} \u{d7} {}", figure(area.width()), figure(area.height()));
    let side = lang.say(face_title(face));
    let names = ecad_electrical::panel::checks::run_names(doc, e);
    let title = match of {
        Drilled::Face(_) => format!("{side} {size}"),
        Drilled::Plate(plate) => {
            let name = names.iter().find(|(id, _)| *id == plate).map(|(_, n)| lang.said(&n.sentence())).unwrap_or_default();
            format!("{name} {size} \u{b7} {side}")
        }
    };
    let from = lang.say(match corner {
        FaceCorner::BottomLeft => "Hole centres in mm from the bottom left corner",
        FaceCorner::BottomRight => "Hole centres in mm from the bottom right corner",
        FaceCorner::TopLeft => "Hole centres in mm from the top left corner",
        FaceCorner::TopRight => "Hole centres in mm from the top right corner",
    });
    let mut lines = vec![(title, Tone::Ink), (from.to_string(), Tone::Ink)];
    if !found.plates.is_empty() {
        let book = ecad_model::document::book::Book::of(doc);
        let named = |(id, n): &(PanelItemId, RunName)| match drilling_page_of(doc, *id) {
            Some(p) => lang.said(&Sentence::new("{plate} (page {page})").with("plate", n.lower()).with("page", book.number(doc, p))),
            None => lang.said(&n.lower()),
        };
        let names: Vec<String> = names.iter().filter(|(id, _)| found.plates.contains(id)).map(named).collect();
        lines.push((lang.said(&Sentence::new("The holes in {plates} are not on this drawing").with("plates", names.join(", "))), Tone::Ink));
    }
    let without = &found.without;
    if !without.is_empty() {
        let mut tags: Vec<String> = without.iter().take(MOST_NAMED).map(|d| ecad_electrical::devices::tags::tag_words(doc, *d)).collect();
        if without.len() > MOST_NAMED {
            tags.push(lang.said(&Sentence::new("and {n} more").with("n", without.len() - MOST_NAMED)));
        }
        lines.push((lang.said(&Sentence::new("No hole given for {tags}").with("tags", tags.join(", "))), Tone::Missing));
    }
    let step = 1.6 * pen.draw.style(TextKind::Description).height;
    let below = pen.on_face(if corner.is_top() { LINE_OFF } else { HOLE_ROOM });
    let Some(at) = pen.l.view_to_page(pen.on, FacePt::new((area.x0 + area.x1) / 2.0, area.y0 - below)) else { return };
    for (i, (line, tone)) in lines.iter().enumerate() {
        pen.text_at(Pt::new(at.x, at.y - step * i as f64), line, TextKind::Description, HAlign::Center, VAlign::Top, 0.0, *tone);
    }
}
