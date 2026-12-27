//! A depth view of a panel layout page: the cabinet cut open, seen from its left or its right, with the plate, the door and what stands
//! on both ([`ecad_electrical::panel::depth`]). It is worked out on every draw; nothing is placed in one.
//!
//! # Semantics
//! - A device is drawn with its outline from 3D, from the right the same one mirrored, all of it in one: what stands before the door and what
//!   is behind. While there is none that fits ([`Views::from_side`]) a box of its size stands in, or the outline of the parts its shape gives it. The page's Device
//!   detail changes none of them.
//! - An outline stands where the sizes put the device: on its rail or its face, or as far through the door as 3D has it. What is measured and said
//!   comes from the sizes alone, with an outline as without.
//! - The nearest to whoever looks covers what is behind it. A device's parts are its footprint's, so a click on one selects the device
//!   as it does on its face.
//! - What is not known is dashed in the missing-data colour at a size that only shows where it would be: a device with no depth, one in the door with no
//!   depth behind, and with no plate to door the plate and all on it. The caption names what is missing, and never says that the
//!   door clears.
//! - Only what meets and the two things with the smallest gap have their tag: a page of six views is at 1:20.
//! - A caption takes the lines the sheet has under the view; with too few, what meets comes first, then what is not checked.

use std::collections::BTreeMap;

use ecad_canvas::doc::{HAlign, VAlign};
use ecad_electrical::checks::Sentence;
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::panel::depth::{Box3, Cabinet, Depth, Findings, Solid, Thing, depth, findings, seen};
use ecad_electrical::panel::geometry::Rect;
use ecad_electrical::panel::labels::{self, Around, Box2, Wanted};
use ecad_electrical::panel::layout::{BELOW_FACES, FaceLayout, HeightAt};
use ecad_electrical::panel::part_view::PartView;
use ecad_electrical::panel::patch::{Block, Front, turned_back};
use ecad_electrical::panel::{Footprint, footprint_area, footprints};
use ecad_electrical::wires::label_grid::Grid;
use ecad_model::look::TextKind;
use ecad_model::objects::panel::{Axis, DepthFrom, Face, FacePt, View};
use ecad_model::{Document, Enclosure, EnclosureId, PanelItemKind, Pt, RepresentationId};

use super::clear::Seen;
use super::draw::{
    CAPTION_OFFSET, CONTINUOUS, DASHED, FACE_WEIGHT, FOOTPRINT_WEIGHT, OVERALL_OFFSET, PanelObject, PanelPart, Pen, Sheet, THIN_WEIGHT, Tone,
    UPWARDS, line_part,
};
use super::views::Views;
use crate::styles::draw::DrawStyles;

/// How thick the mounting plate is drawn, millimetres: its datasheet thickness is not kept.
const PLATE: f64 = 2.5;
/// How deep a device with no depth is drawn, millimetres, in a cabinet with room for it.
const NOMINAL: f64 = 40.0;
/// How far above the cabinet's bottom the plate to door is dimensioned, paper millimetres.
const ROOM_UP: f64 = 6.0;
/// From one line of a caption to the next, in text heights.
const LINE: f64 = 1.6;

/// Draws the depth views the page of `sheet` shows of enclosure `e`, `enc`.
pub(super) fn views(doc: &Document, e: EnclosureId, enc: &Enclosure, sheet: &Sheet<'_>, out: &mut Vec<PanelPart>) {
    let shown: Vec<DepthFrom> = sheet
        .l
        .views()
        .filter_map(|v| match v {
            View::Depth(from) => Some(from),
            View::Face(_) => None,
        })
        .collect();
    if shown.is_empty() {
        return;
    }
    let depth = depth(doc, e, enc);
    let found = findings(doc, e, enc, &depth);
    let named = found.named.iter().map(|(i, n)| (*i, Language::of(doc).said(n))).collect::<Vec<_>>();
    let standing: BTreeMap<RepresentationId, Footprint> = footprints(doc, e).into_iter().map(|f| (f.rep, f)).collect();
    let sides: Vec<Option<Side<'_>>> = things(&depth).map(|parts| Side::of(doc, sheet.views, &standing, parts)).collect();
    for from in shown {
        view(doc, e, enc, from, &depth, &sides, &found, &named, sheet, out);
    }
}

/// The solids of each thing in turn: a device with a shape has one for each part of it.
fn things(depth: &Depth) -> impl Iterator<Item = &[Solid]> {
    depth.solids.chunk_by(|a, b| a.of == b.of)
}

/// The outline of a device from the cabinet's left, and where it stands.
struct Side<'a> {
    view: &'a PartView,
    /// What the whole device covers of its face, whatever parts its shape has.
    area: Rect,
    /// It is drawn the other way round than 3D gave it.
    mirrored: bool,
    /// From where to where it reaches out of its face, less than 0 behind it.
    reach: (f64, f64),
}

impl<'a> Side<'a> {
    /// That of the device of `parts`; `None` when its box or its shape stands in.
    fn of(doc: &Document, views: &'a Views, standing: &BTreeMap<RepresentationId, Footprint>, parts: &[Solid]) -> Option<Side<'a>> {
        // The deepest part is as deep as the device.
        let s = parts.iter().max_by(|a, b| a.depth.unwrap_or(0.0).total_cmp(&b.depth.unwrap_or(0.0)))?;
        let Thing::Device(_, rep) = s.of else { return None };
        let f = standing.get(&rep)?;
        let (view, mirrored) = views.from_side(doc, f, s.whole()?)?;
        let deep = f64::from(view.size()[0]) / 100.0;
        // What goes through its face is as far before it as 3D says while it is on that face; the rest stands on what it is on.
        let to = if s.behind.is_some_and(|b| b > 0.0) {
            let in_3d = f.place.in_3d.as_ref().filter(|d| d.face == s.face).and_then(|d| d.shape);
            in_3d.map_or(s.from + s.depth?, |d| d.front.0)
        } else {
            s.from + deep
        };
        Some(Side { view, area: footprint_area(doc, f), mirrored, reach: (to - deep, to) })
    }
}

/// A piece of the view: all of a thing, or what of it is before or behind its face.
struct Piece<'a> {
    /// Its thing's first solid, by its place in the list.
    of: usize,
    /// Its boxes, seen as one.
    at: Vec<Box3>,
    /// Its place and its depth are known.
    known: bool,
    /// Nobody typed its own depth.
    blank: bool,
    /// The outline drawn in place of its one box.
    side: Option<&'a Side<'a>>,
}

impl Piece<'_> {
    /// The ends of it from left to right in the cabinet.
    fn x(&self) -> (f64, f64) {
        self.at.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), b| (lo.min(b.x().0), hi.max(b.x().1)))
    }
}

/// What is drawn of `depth` in `cabinet`, which has a place for its plate, with the depth a blank one is drawn with.
fn pieces<'a>(cabinet: &Cabinet<'_>, depth: &Depth, sides: &'a [Option<Side<'a>>], room_known: bool, nominal: f64) -> Vec<Piece<'a>> {
    let mut out = Vec::new();
    let mut of = 0;
    for (parts, side) in things(depth).zip(sides) {
        let known = room_known || parts.iter().all(|s| s.face != Face::Plate);
        let side = side.as_ref().filter(|_| known);
        let mut add = |reach: &dyn Fn(&Solid) -> (f64, f64), blank: bool| {
            let boxed = |s: &Solid| Some(reach(s)).filter(|(from, to)| to > from).and_then(|r| cabinet.boxed(s.face, &s.area, r));
            let at: Vec<Box3> = parts.iter().filter_map(boxed).collect();
            if !at.is_empty() {
                out.push(Piece { of, at, known: known && !blank, blank, side: None });
            }
        };
        match side {
            Some(side) => {
                let at = parts.first().and_then(|s| cabinet.boxed(s.face, &side.area, side.reach));
                out.extend(at.map(|b| Piece { of, at: vec![b], known, blank: false, side: Some(side) }));
            }
            None => {
                add(&|s| (s.from, s.from + s.depth.unwrap_or(nominal)), parts.iter().any(|s| s.depth.is_none()));
                add(&|s| (-s.behind.unwrap_or(nominal), 0.0), parts.iter().any(|s| s.behind.is_none()));
            }
        }
        of += parts.len();
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn view(
    doc: &Document, e: EnclosureId, enc: &Enclosure, from: DepthFrom, depth: &Depth, sides: &[Option<Side<'_>>], found: &Findings,
    named: &[(usize, String)], sheet: &Sheet<'_>, out: &mut Vec<PanelPart>,
) {
    let (l, draw) = (sheet.l, sheet.draw);
    let on = View::Depth(from);
    let cabinet_part = PanelObject::Depth(e, from);
    let (deep, high) = (enc.size.depth.0, enc.size.height.0);
    let room_known = enc.room.is_some();
    // With no plate to door the plate is drawn near the back, dashed.
    let nominal = NOMINAL.min(deep / 5.0);
    let own = Cabinet::new(enc);
    let cabinet = if room_known { own } else { own.with_plate((deep * 0.15).min(NOMINAL)) };
    let place = |b: &Box3| seen(b, from, enc);

    let mut pen = Pen { l, draw, on, of: cabinet_part, out: &mut *out };
    pen.rect(&Rect { x0: 0.0, y0: 0.0, x1: deep, y1: high }, FACE_WEIGHT, CONTINUOUS, Tone::Ink);
    if let Some(p) = cabinet.sheet(Face::Plate) {
        let ((_, front), up) = (p.z(), p.y());
        let bar = Box3([p.x(), up, (front - PLATE, front)]);
        let (linetype, tone) = if room_known { (CONTINUOUS, Tone::Ink) } else { (DASHED, Tone::Missing) };
        pen.rect(&place(&bar), FACE_WEIGHT, linetype, tone);
    }
    if let Some(r) = cabinet.sheet(Face::DoorOutside).map(|d| place(&d)) {
        pen.line(FacePt::new(r.x0, r.y0), FacePt::new(r.x0, r.y1), FOOTPRINT_WEIGHT, CONTINUOUS, Tone::Ink);
    }

    let mut pieces = pieces(&cabinet, depth, sides, room_known, nominal);
    // The one furthest from whoever looks first.
    match from {
        DepthFrom::Left => pieces.sort_by(|a, b| b.x().0.total_cmp(&a.x().0)),
        DepthFrom::Right => pieces.sort_by(|a, b| a.x().1.total_cmp(&b.x().1)),
    }
    let part_of = |p: &Piece| {
        Some(match depth.solids.get(p.of)?.of {
            Thing::Device(_, rep) => (PanelObject::Footprint(rep), FOOTPRINT_WEIGHT, Tone::Ink),
            Thing::Busbar(_, id) => (PanelObject::Item(id), FOOTPRINT_WEIGHT, Tone::Ink),
            Thing::Run(id) => (PanelObject::Item(id), THIN_WEIGHT, Tone::Ink2),
        })
    };
    let is_trunking = |of: PanelObject| matches!(of, PanelObject::Item(i) if doc.panel_items().get(&i).is_some_and(|it| matches!(it.kind, PanelItemKind::Trunking { .. })));
    let mut outline = |p: &Piece, over: bool| {
        let first = out.len();
        let Some((of, weight, tone)) = part_of(p) else { return Vec::new() };
        let (linetype, tone) = if p.known { (CONTINUOUS, tone) } else { (DASHED, Tone::Missing) };
        let covers: Vec<Rect> = p.at.iter().map(&place).collect();
        let mut pen = Pen { l, draw, on, of, out: &mut *out };
        if let (Some(side), Some(r)) = (p.side, covers.first()) {
            pen.side(side.view, r.centre(), side.mirrored != (from == DepthFrom::Right), !over);
            return Seen::on(out.get(first..).unwrap_or(&[]), draw).front.outline;
        }
        if !over {
            covers.iter().for_each(|r| pen.blank(r));
        }
        for path in ecad_electrical::panel::shape::outline(&covers) {
            pen.closed(path.into_iter().map(|(x, y)| FacePt::new(x, y)), weight, linetype, tone);
        }
        if !over && is_trunking(of) {
            covers.iter().for_each(|r| pen.hatch(r));
        }
        Vec::new()
    };
    let rims: Vec<Vec<(Pt, Pt)>> = pieces.iter().map(|p| outline(p, false)).collect();
    // What meets lies in one place on the drawing too: both are seen whole.
    let is_named = |p: &Piece| named.iter().any(|(i, _)| *i == p.of);
    for p in pieces.iter().filter(|p| is_named(p)) {
        outline(p, true);
    }

    let mut pen = Pen { l, draw, on, of: cabinet_part, out: &mut *out };
    let off = pen.on_face(OVERALL_OFFSET);
    pen.dimension(FacePt::new(0.0, 0.0), FacePt::new(deep, 0.0), Axis::Horizontal, -off, None, Tone::Ink2);
    match l.height_at(on) {
        Some(HeightAt::Left) => pen.dimension(FacePt::new(0.0, 0.0), FacePt::new(0.0, high), Axis::Vertical, -off, None, Tone::Ink2),
        Some(HeightAt::Right) => pen.dimension(FacePt::new(deep, 0.0), FacePt::new(deep, high), Axis::Vertical, off, None, Tone::Ink2),
        None => {}
    }
    if let Some(front) = own.plate() {
        let y = pen.on_face(ROOM_UP).min(high / 4.0);
        let (a, b) = if from == DepthFrom::Left { (front, deep) } else { (0.0, deep - front) };
        pen.dimension(FacePt::new(a, y), FacePt::new(b, y), Axis::Horizontal, 0.0, None, Tone::Ink2);
    }
    let boxes: Vec<(usize, Box2)> =
        pieces.iter().enumerate().flat_map(|(i, p)| p.at.iter().filter_map(move |b| Some((i, l.view_box(on, &place(b))?)))).collect();
    let mut names = Names { l, draw, on, boxes: Grid::default(), rims, written: Vec::new() };
    boxes.iter().for_each(|(i, b)| names.boxes.insert(*b, (*i, *b)));
    names.tags(&pieces, &boxes, named, enc, from, &part_of, out);
    names.blanks(doc, &pieces, &boxes, &part_of, out);
    caption(doc, enc, from, found, l, draw, cabinet_part, out);
}

/// Writes the texts on the boxes of a view.
struct Names<'a> {
    l: &'a FaceLayout,
    draw: &'a DrawStyles,
    on: View,
    /// The boxes by where they are, each with the place of its piece in the drawing order.
    boxes: Grid<(usize, Box2)>,
    /// The outline drawn in place of each box, by the same place; empty for a box.
    rims: Vec<Vec<(Pt, Pt)>>,
    written: Vec<Box2>,
}

impl Names<'_> {
    /// What the `i`th drawn covers: its outline, or the edges of its box `at`.
    fn rim(&self, i: usize, at: Box2) -> Vec<(Pt, Pt)> {
        if let Some(rim) = self.rims.get(i).filter(|r| !r.is_empty()) {
            return rim.clone();
        }
        let c = [at.0, Pt::new(at.1.x, at.0.y), at.1, Pt::new(at.0.x, at.1.y)];
        vec![(c[0], c[1]), (c[1], c[2]), (c[2], c[3]), (c[3], c[0])]
    }

    /// Writes `value` on the part that is seen of box `at`, the `i`th drawn, level or else upwards; `false` where it has no room.
    fn on_box(&mut self, i: usize, at: Box2, value: &str, kind: TextKind, tone: Tone, of: PanelObject, out: &mut Vec<PanelPart>) -> bool {
        let nearer = self.boxes.near(&at).into_iter().filter(|(n, b)| *n > i && !labels::apart(*b, at)).map(|(_, b)| *b);
        let front = Front {
            outline: self.rim(i, at),
            lines: Vec::new(),
            taken: nearer.chain(self.written.iter().copied().filter(|b| !labels::apart(*b, at))).collect(),
        };
        let mut pen = Pen { l: self.l, draw: self.draw, on: self.on, of, out };
        let h = self.draw.style(kind).height;
        let half = pen.wide(value, kind) / 2.0;
        let block = Block { half, up: h / 2.0, down: h / 2.0, rooms: [0.5 * h, 0.2 * h], step: h / 4.0 };
        let middle = Pt::new((at.0.x + at.1.x) / 2.0, (at.0.y + at.1.y) / 2.0);
        let level = front.patch(&block, middle).map(|p| (p, 0.0, (half, h / 2.0)));
        let turned = || front.turned().patch(&block, Pt::new(middle.y, -middle.x)).map(|p| (turned_back(p), UPWARDS, (h / 2.0, half)));
        let Some((p, rotation, (dx, dy))) = level.or_else(turned) else { return false };
        pen.text_at(p, value, kind, HAlign::Center, VAlign::Middle, rotation, tone);
        self.written.push((Pt::new(p.x - dx, p.y - dy), Pt::new(p.x + dx, p.y + dy)));
        true
    }

    /// The names of what meets and of the two with the smallest gap: on their boxes, else beside them with a leader.
    #[allow(clippy::too_many_arguments)]
    fn tags(
        &mut self, pieces: &[Piece], boxes: &[(usize, Box2)], named: &[(usize, String)], enc: &Enclosure, from: DepthFrom,
        part_of: &dyn Fn(&Piece) -> Option<(PanelObject, u16, Tone)>, out: &mut Vec<PanelPart>,
    ) {
        let mut beside: Vec<(&str, PanelObject, Box2, usize)> = Vec::new();
        for (solid, name) in named {
            // The largest box of it first: what stands in front of the door may be thin.
            let size = |b: &Box2| (b.1.x - b.0.x) * (b.1.y - b.0.y);
            let mut own: Vec<(usize, Box2)> = boxes.iter().copied().filter(|(i, _)| pieces.get(*i).is_some_and(|p| p.of == *solid)).collect();
            own.sort_by(|a, b| size(&b.1).total_cmp(&size(&a.1)));
            let Some((first, at)) = own.first().copied() else { continue };
            let Some((of, ..)) = pieces.get(first).and_then(part_of) else { continue };
            if !own.iter().any(|(i, b)| self.on_box(*i, *b, name, TextKind::Tag, Tone::Ink, of, out)) {
                beside.push((name, of, at, first));
            }
        }
        if beside.is_empty() {
            return;
        }
        let height = self.draw.style(TextKind::Tag).height;
        let pen = Pen { l: self.l, draw: self.draw, on: self.on, of: PanelObject::Depth(EnclosureId(0), from), out: &mut Vec::new() };
        let asked: Vec<Wanted> =
            beside.iter().map(|(name, _, to, _)| Wanted { to: *to, forms: vec![(pen.wide(name, TextKind::Tag), height)] }).collect();
        let around = Around {
            devices: boxes.iter().map(|(_, b)| *b).collect(),
            texts: self.written.clone(),
            bounds: self.l.depth_box(enc, from),
            height,
            ..Around::default()
        };
        for ((name, of, to, i), place) in beside.iter().zip(labels::place(&asked, &around)) {
            let mut pen = Pen { l: self.l, draw: self.draw, on: self.on, of: *of, out: &mut *out };
            let Some(p) = place else {
                // No place anywhere: turned up over it.
                let over = Pt::new((to.0.x + to.1.x) / 2.0, to.1.y + self.l.paper(1.0));
                pen.text_at(over, name, TextKind::Tag, HAlign::Left, VAlign::Middle, UPWARDS, Tone::Ink);
                continue;
            };
            let middle = Pt::new((p.area.0.x + p.area.1.x) / 2.0, (p.area.0.y + p.area.1.y) / 2.0);
            pen.text_at(middle, name, TextKind::Tag, HAlign::Center, VAlign::Middle, 0.0, Tone::Ink);
            // On the outline, where that lies within its box.
            let front = Front { outline: self.rim(*i, *to), ..Front::default() };
            let end = front.edge_at(p.leader.1.x, p.leader.1.y).unwrap_or(p.leader.1);
            out.push(line_part(*of, p.leader.0, end));
            self.written.push(p.area);
        }
    }

    /// `depth?` on each box whose depth nobody typed, where it is seen and has the room; the nearest first.
    fn blanks(
        &mut self, doc: &Document, pieces: &[Piece], boxes: &[(usize, Box2)], part_of: &dyn Fn(&Piece) -> Option<(PanelObject, u16, Tone)>,
        out: &mut Vec<PanelPart>,
    ) {
        let says = Language::of(doc).say("depth?").to_string();
        for (i, at) in boxes.iter().rev() {
            let Some(p) = pieces.get(*i).filter(|p| p.blank) else { continue };
            // A rail and a trunking run have their depth; a device or a busbar may be waiting for it.
            let Some((of, ..)) = part_of(p) else { continue };
            self.on_box(*i, *at, &says, TextKind::ManufacturerPartNo, Tone::Missing, of, out);
        }
    }
}

/// The caption under the view: which it is, then what meets or the smallest gap, then what is not checked.
#[allow(clippy::too_many_arguments)]
fn caption(
    doc: &Document, enc: &Enclosure, from: DepthFrom, found: &Findings, l: &FaceLayout, draw: &DrawStyles, of: PanelObject, out: &mut Vec<PanelPart>,
) {
    let on = View::Depth(from);
    let lang = Language::of(doc);
    let title = lang.say(match from {
        DepthFrom::Left => "Depth, from the left",
        DepthFrom::Right => "Depth, from the right",
    });
    let mut pen = Pen { l, draw, on, of, out };
    let Some(foot) = l.view_to_page(on, FacePt::new(enc.size.depth.0 / 2.0, 0.0)) else { return };
    let height = draw.style(TextKind::Description).height;
    let top = foot.y - l.paper(CAPTION_OFFSET);
    // Down to the drawing area's edge, and at least the room every view has.
    let room = (top - l.paper(l.area.1)).max(l.paper(BELOW_FACES - CAPTION_OFFSET));
    let lines = ((room / height - 1.0) / LINE + 1.0 + 1e-6).floor().max(1.0) as usize;
    let width = l.caption_width(enc, on);
    let wrapped = |text: &str, tone: Tone| wrap(&pen, text, width).into_iter().map(move |t| (t, tone)).collect::<Vec<_>>();
    let mut said = wrapped(title, Tone::Ink);
    let missing = |of: &[Sentence]| of.iter().flat_map(|t| wrapped(&lang.said(t), Tone::Missing)).collect::<Vec<_>>();
    let (met, unchecked) = (missing(&found.met), missing(&found.unchecked));
    let gap = found.gap.iter().flat_map(|t| wrapped(&lang.said(t), Tone::Ink)).collect::<Vec<_>>();
    // With too few lines for all, a gap gives way to what was not checked: read alone it would say too much.
    let gap_last = said.len() + met.len() + gap.len() + unchecked.len() > lines;
    let (first, then) = if gap_last { (unchecked, gap) } else { (gap, unchecked) };
    said.extend(met);
    said.extend(first);
    said.extend(then);
    if said.len() > lines {
        said.truncate(lines);
        if let Some((last, _)) = said.last_mut() {
            last.push('\u{2026}');
        }
    }
    for (n, (text, tone)) in said.iter().enumerate() {
        let y = top - n as f64 * LINE * height;
        pen.text_at(Pt::new(foot.x, y), text, TextKind::Description, HAlign::Center, VAlign::Top, 0.0, *tone);
    }
}

/// `text` in lines no wider than `width` where its words allow.
fn wrap(pen: &Pen<'_>, text: &str, width: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if pen.wide(&format!("{line} {word}"), TextKind::Description) <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}
