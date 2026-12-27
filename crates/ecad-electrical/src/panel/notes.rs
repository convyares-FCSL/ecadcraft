//! The notes a panel layout view prints beside it: which margin each goes in, where, and which do not fit.
//!
//! # Semantics
//! - A view prints the note of each item it shows that has one (a rail, trunking run, cut-out or busbar on its face,
//!   any part of it inside its window), with a leader to the shown part of the item ([`targets`]).
//! - A trunking run's note also prints on a view that does not show that run but shows another run of the same size
//!   with no note of its own (`ALL TRUNKING 50x75 SLOTTED` on every page with trunking): its leader goes to that run.
//! - Any other note goes in the margin nearer its item: on a view of one face, left of the window when the item's shown part
//!   is nearer the window's left edge (or as near), else right of it ([`Side`]).
//! - A cut-out's short note stands by the cut-out, with no leader, where nothing is in its way.
//! - On a page of several views any other note stands beside its own view, in the room up to the next view or the edge of the drawing area: the plate's at the left, those of
//!   the views at the right of the door at the right ([`is_at_right`]), the others' at the side nearer the item, and at the
//!   other side where only that leader is clear; level with the item, or as near that as there is room. No leader crosses another view, and no note stands on a text, a dimension or a caption.
//! - No leader runs through the figures of an overall height: its note stands a little higher or lower.
//! - A left note is right-aligned in the left column, a right note left-aligned in the right column, its first line
//!   level with the item's middle, its leader to the item's near edge. Notes in one column never overlap: top down,
//!   each starts level with its item or under the note above it. A note pushed down so its leader would run through a
//!   device leads to the point of the item's near edge level with it instead.
//! - Notes come first in the left column; the cable-entry list fills the room below the lowest one.
//! - A note that would run below the drawing area does not print. It is never dropped silently: the commands that set
//!   a note say so in their result ([`not_shown_words`]) and Checks lists it, page by page ([`not_shown`]).
//! - Lines wrap at spaces to the column's width, a character counted as [`CHAR_WIDTH`] of the text's height.

use ecad_model::look::{Look, TextKind};
use ecad_model::objects::panel::{Axis, PanelView, View};
use ecad_model::{Document, Enclosure, EnclosureId, Face, PageId, PageKind, PanelItemId, PanelItemKind, Pt};

use crate::panel::geometry::{Rect, item_rect};
use crate::panel::labels::{Box2, apart};
use crate::panel::layout::{
    BELOW_FACES, FINDING_ROOM, FaceLayout, HeightAt, LEFT_OF_FACES, NOTE_ROOM, OVERALL_OFFSET, TICK, Window, layout, view_size,
};
use crate::wires::label_grid::{Grid, grown};

/// Paper millimetres between a note's lines and between notes.
pub const NOTE_LINE: f64 = 1.5;
/// Paper millimetres between a note written by its cut-out and the end of the cut-out's cross.
const NOTE_OFF: f64 = 0.8;
/// A character's width as a share of the text's height, for wrapping.
pub const CHAR_WIDTH: f64 = 0.62;

/// The margin of a view a note prints in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A note a view prints, before it is placed: the item it belongs to, the part of an item its leader goes to (face
/// millimetres on `face`: the item's shown part, or a same-size trunking run's), and its margin.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub item: PanelItemId,
    pub face: Face,
    pub rect: Rect,
    pub side: Side,
    pub note: String,
}

/// One note as a view prints it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedNote {
    pub item: PanelItemId,
    /// Its lines end at `x` at the left of its item, and start there at the right.
    pub side: Side,
    pub x: f64,
    /// The top of its first line, page units.
    pub top: f64,
    pub lines: Vec<String>,
    /// From the note to its item; `None` for one written by its item.
    pub leader: Option<(Pt, Pt)>,
}

/// The notes of one view: those it prints and those that do not fit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NotePlan {
    pub placed: Vec<PlacedNote>,
    /// Items whose note the view should print but has no room for, top down.
    pub not_shown: Vec<PanelItemId>,
    /// The right edge of the column left of all views, page units.
    pub right: f64,
    /// The text's height and one line's pitch, page units.
    pub height: f64,
    pub line: f64,
}

impl NotePlan {
    /// The bottom of the lowest note printed left of all views, page units; `None` with none.
    pub fn bottom(&self) -> Option<f64> {
        self.placed
            .iter()
            .filter(|n| n.side == Side::Left && n.x - wide(&n.lines, self.height) < self.right)
            .map(|n| n.top - self.line * n.lines.len() as f64)
            .reduce(f64::min)
    }
}

/// How wide `lines` of `height` high text are, counted as they are wrapped.
fn wide(lines: &[String], height: f64) -> f64 {
    lines.iter().map(|x| x.chars().count()).max().unwrap_or(0) as f64 * height * CHAR_WIDTH
}

/// `text` broken at spaces into lines of at most `width` characters.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= width => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// `r` cut to window `w`; `None` when nothing of it is inside.
fn shown_part(r: Rect, w: &Window) -> Option<Rect> {
    let c = Rect { x0: r.x0.max(w.lo.x.0), y0: r.y0.max(w.lo.y.0), x1: r.x1.min(w.hi.x.0), y1: r.y1.min(w.hi.y.0) };
    (c.x0 < c.x1 && c.y0 < c.y1).then_some(c)
}

/// Whether beside several views the notes of what is on `face` stand at the right: it is right of the outside of the door.
pub(crate) fn is_at_right(face: Face) -> bool {
    matches!(face, Face::RightOutside | Face::BackOutside)
}

/// The notes of enclosure `e` a page prints, with the part of an item each leads to and on a page of one view its margin: `view` what the page
/// shows, and `shown` what a page of one view shows (its window or the whole face; `None` for several views). A drilling drawing prints
/// a cut-out's note as its name, and no other.
pub fn targets(doc: &Document, e: EnclosureId, view: &PanelView, shown: Option<Window>) -> Vec<Target> {
    if view.drilling().is_some() {
        return Vec::new();
    }
    let items: Vec<(PanelItemId, &ecad_model::PanelItem, Rect)> = doc
        .panel_items()
        .iter()
        .filter(|(_, it)| it.enclosure == e && view.shows_face(it.face))
        .filter_map(|(id, it)| Some((*id, it, item_rect(&it.kind).or_else(|| crate::panel::busbar_span(doc, it).map(|s| s.over))?)))
        .collect();
    let on_view = |face: Face, r: Rect| match &shown {
        Some(w) if w.face != face => None,
        Some(w) => shown_part(r, w),
        None => Some(r),
    };
    let size = |k: &PanelItemKind| match k {
        PanelItemKind::Trunking { width, depth, .. } => Some((width.0, depth.0)),
        _ => None,
    };
    let mut out = Vec::new();
    for (id, it, r) in &items {
        let Some(note) = it.note.as_ref() else { continue };
        let rect = on_view(it.face, *r).or_else(|| {
            // A trunking run's note leads to a shown run of its size with no note of its own: the longest shown.
            let own = size(&it.kind)?;
            items
                .iter()
                .filter(|(_, o, _)| o.note.is_none() && o.face == it.face && size(&o.kind) == Some(own))
                .filter_map(|(_, o, r)| on_view(o.face, *r))
                .max_by(|a, b| (a.width() + a.height()).total_cmp(&(b.width() + b.height())))
        });
        let Some(rect) = rect else { continue };
        let side = match &shown {
            Some(w) if rect.centre().x.0 - w.lo.x.0 > w.hi.x.0 - rect.centre().x.0 => Side::Right,
            _ => Side::Left,
        };
        out.push(Target { item: *id, face: it.face, rect, side, note: note.as_str().to_string() });
    }
    out
}

/// Whether segment `a`–`b` runs through the inside of rectangle `lo`–`hi`.
pub(crate) fn crosses(a: Pt, b: Pt, lo: Pt, hi: Pt) -> bool {
    #[cfg(feature = "test-counts")]
    crate::dev::count_box();
    // Liang–Barsky against the rectangle shrunk a hair, so a leader ending on an edge does not count.
    let eps = 1e-6;
    let (lo, hi) = (Pt::new(lo.x + eps, lo.y + eps), Pt::new(hi.x - eps, hi.y - eps));
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.x - lo.x), (dx, hi.x - a.x), (-dy, a.y - lo.y), (dy, hi.y - a.y)] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return false;
            }
            continue;
        }
        let t = q / p;
        if p < 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 >= t1 {
            return false;
        }
    }
    true
}

/// The notes of enclosure `e` on `page`, laid out as `l`, with text `height` high (page units).
pub fn plan(doc: &Document, page: PageId, e: EnclosureId, l: &FaceLayout, height: f64) -> NotePlan {
    let Some(enc) = doc.enclosures().get(&e) else { return NotePlan::default() };
    let Some(right) = l.column_right(enc) else { return NotePlan::default() };
    let line = height + l.paper(NOTE_LINE);
    let mut plan = NotePlan { right, height, line, ..NotePlan::default() };
    let mut items: Vec<(Target, Pt)> = targets(doc, e, &l.view, l.shown)
        .into_iter()
        .filter_map(|t| {
            let c = t.rect.centre();
            let middle = l.to_page(t.face, c)?;
            Some((t, middle))
        })
        .collect();
    if items.is_empty() {
        return plan;
    }
    items.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
    let mut ground = Ground::new(doc, page, e, enc, l, height);
    let rest = by_item(doc, enc, l, items, &mut ground, &mut plan);
    if l.shown.is_some() {
        in_margins(enc, l, rest, &ground, &mut plan);
    } else {
        beside_views(enc, l, rest, ground, &mut plan);
    }
    plan
}

/// A column of notes: the edge its text is aligned to, towards the item, and how wide it is, page units.
#[derive(Clone, Copy)]
struct Column {
    side: Side,
    edge: f64,
    width: f64,
}

impl Column {
    /// `note` broken into its lines, of `height` high text.
    fn lines(&self, note: &str, height: f64) -> Vec<String> {
        wrap(note, (self.width / (height * CHAR_WIDTH)).floor().max(10.0) as usize)
    }

    /// Where the leader of a note whose first line's top is `top` starts: past the column's edge by `gap`, level with the middle of that line.
    fn start(&self, top: f64, height: f64, gap: f64) -> Pt {
        Pt::new(if self.side == Side::Left { self.edge + gap } else { self.edge - gap }, top - height / 2.0)
    }

    /// Where a leader from `from` ends on `item`: level with the item's middle, or level with the note where only that way is `clear`.
    fn end(&self, from: Pt, item: Box2, clear: impl Fn(Pt, Pt) -> bool) -> Pt {
        let x = if self.side == Side::Left { item.0.x } else { item.1.x };
        let middle = Pt::new(x, (item.0.y + item.1.y) / 2.0);
        let level = Pt::new(x, from.y.clamp(item.0.y, item.1.y));
        if !clear(from, middle) && clear(from, level) { level } else { middle }
    }
}

/// Places `items` in the two margins of a page of one view.
fn in_margins(enc: &Enclosure, l: &FaceLayout, items: Vec<(Target, Pt)>, ground: &Ground, plan: &mut NotePlan) {
    let height = plan.height;
    let floor = l.paper(l.area.1);
    let left = Column { side: Side::Left, edge: plan.right, width: l.column_width(enc, true) };
    let right = l.column_left(enc).map(|edge| Column { side: Side::Right, edge, width: l.column_width(enc, false) });
    let (mut next_left, mut next_right) = (f64::INFINITY, f64::INFINITY);
    for (t, middle) in items {
        let (column, next) = match right.filter(|_| t.side == Side::Right) {
            Some(c) => (c, &mut next_right),
            None => (left, &mut next_left),
        };
        let lines = column.lines(&t.note, height);
        let Some(on) = l.box_on_page(t.face, &t.rect) else { continue };
        let leader = |top: f64| {
            let from = column.start(top, height, l.paper(1.0));
            (from, column.end(from, on, |a, b| ground.is_clear_of_devices(a, b)))
        };
        // Level with its item or under the note above, and off that far enough for its leader to miss the overall height.
        let level = (middle.y + height / 2.0).min(*next);
        let past = |step: f64| {
            let mut top = level;
            while ground.on_a_height(leader(top)) {
                top += step;
            }
            (top <= *next && top - plan.line * lines.len() as f64 >= floor).then_some(top)
        };
        let top = [past(height / 2.0), past(-height / 2.0)].into_iter().flatten().min_by(|a, b| (a - level).abs().total_cmp(&(b - level).abs()));
        let Some(top) = top else {
            plan.not_shown.push(t.item);
            continue;
        };
        *next = top - plan.line * lines.len() as f64 - l.paper(NOTE_LINE);
        plan.placed.push(PlacedNote { item: t.item, side: column.side, x: column.edge, top, lines, leader: Some(leader(top)) });
    }
}

/// What the page has on it already, each thing found by where it is.
struct Ground {
    /// Each view, and that with the room its height dimension, width dimension and caption take.
    views: Vec<(View, Box2, Box2)>,
    /// Devices and holes, with the cut-out a hole is.
    solid: Grid<(Option<PanelItemId>, Box2)>,
    /// Rails and trunking.
    runs: Grid<Box2>,
    /// Texts and dimensions, the notes placed so far among them.
    written: Grid<Box2>,
    leaders: Grid<(Pt, Pt)>,
    /// The figures of the views' overall heights.
    heights: Vec<Box2>,
}

/// The box round a dimension's line and figures.
fn dimension_box(doc: &Document, enc: &Enclosure, l: &FaceLayout, kind: &PanelItemKind, height: f64) -> Option<Box2> {
    let PanelItemKind::Dimension { a, b, axis, offset } = kind else { return None };
    let ((face, a), (other, b)) = (crate::panel::anchor_point(doc, enc, a)?, crate::panel::anchor_point(doc, enc, b)?);
    let (a, b) = (l.to_page(face, a)?, l.to_page(other, b).filter(|_| face == other)?);
    let (off, tick, figures) = (l.face(offset.0), l.paper(TICK), l.paper(1.0) + height);
    Some(match axis {
        Axis::Horizontal => (Pt::new(a.x.min(b.x) - tick, a.y + off - tick), Pt::new(a.x.max(b.x) + tick, a.y + off + figures)),
        Axis::Vertical => (Pt::new(a.x + off - figures, a.y.min(b.y) - tick), Pt::new(a.x + off + tick, a.y.max(b.y) + tick)),
    })
}

impl Ground {
    fn new(doc: &Document, page: PageId, e: EnclosureId, enc: &Enclosure, l: &FaceLayout, height: f64) -> Ground {
        let mut g = Ground {
            views: Vec::new(),
            solid: Grid::default(),
            runs: Grid::default(),
            written: Grid::default(),
            leaders: Grid::default(),
            heights: Vec::new(),
        };
        for view in l.views() {
            let shown = match view {
                View::Face(face) => l.shown_box(enc, face),
                View::Depth(from) => l.depth_box(enc, from),
            };
            let Some(b) = shown else { continue };
            let at = |side: HeightAt| if l.height_at(view) == Some(side) { l.paper(LEFT_OF_FACES) } else { 0.0 };
            let below = l.paper(if view.face().is_some() { BELOW_FACES } else { BELOW_FACES + FINDING_ROOM });
            g.views.push((view, b, (Pt::new(b.0.x - at(HeightAt::Left), b.0.y - below), Pt::new(b.1.x + at(HeightAt::Right), b.1.y))));
            let (middle, half) = ((b.0.x + b.1.x) / 2.0, l.caption_width(enc, view).max(b.1.x - b.0.x) / 2.0);
            let caption = (Pt::new(middle - half, b.0.y - below), Pt::new(middle + half, b.0.y));
            g.written.insert(caption, caption);
            let line = l.paper(OVERALL_OFFSET);
            let line = match l.height_at(view).filter(|_| l.window.is_none()) {
                Some(HeightAt::Left) => b.0.x - line,
                Some(HeightAt::Right) => b.1.x + line,
                None => continue,
            };
            let digits = view_size(enc, view).map_or(0, |s| crate::panel::dimension_text(s.height.0).chars().count());
            let (middle, half, gap) = ((b.0.y + b.1.y) / 2.0, digits as f64 * height * CHAR_WIDTH / 2.0, l.paper(NOTE_OFF));
            g.heights.push((Pt::new(line - gap - height, middle - half - gap), Pt::new(line - gap, middle + half + gap)));
        }
        drafted_texts(doc, page).into_iter().for_each(|b| g.written.insert(b, b));
        let stood = crate::panel::footprints(doc, e);
        let areas: Vec<_> = stood.iter().map(|f| (f, crate::panel::footprint_area(doc, f))).collect();
        for b in areas.iter().filter_map(|(f, a)| l.box_on_page(f.place.face, a)) {
            g.solid.insert(b, (None, b));
        }
        // A hole is drawn on both sides of a door or wall, with a cross reaching past it.
        for face in l.faces() {
            for from in [Some(face), face.other_side()].into_iter().flatten() {
                let Some(size) = enc.face(from) else { continue };
                for h in crate::panel::holes::drawn_from(doc, e, from, areas.iter().copied()) {
                    let at = if from == face { h.at } else { from.mirrored(h.at, size) };
                    let Some(b) = l.box_on_page(face, &Rect::centred(at, h.shape.extent())) else { continue };
                    g.solid.insert(b, (h.item.filter(|_| from == face), grown(&b, l.paper(TICK))));
                }
            }
        }
        for it in doc.panel_items().values().filter(|it| it.enclosure == e) {
            match &it.kind {
                // A note may stand on the bare metal of a fitted plate.
                PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. } => {}
                PanelItemKind::Dimension { .. } => dimension_box(doc, enc, l, &it.kind, height).into_iter().for_each(|b| g.written.insert(b, b)),
                PanelItemKind::Busbar { .. } => {
                    let over = crate::panel::busbar_span(doc, it).and_then(|s| l.box_on_page(it.face, &s.over));
                    over.into_iter().for_each(|b| g.solid.insert(b, (None, b)));
                }
                PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. } => {
                    let run = item_rect(&it.kind).and_then(|r| l.box_on_page(it.face, &r));
                    run.into_iter().for_each(|b| g.runs.insert(b, b));
                }
            }
        }
        g
    }

    /// A text or dimension over which box `b` would stand.
    fn text_at(&self, b: &Box2) -> Option<Box2> {
        self.written.near(b).into_iter().copied().find(|w| !apart(*b, *w))
    }

    /// What box `b`, a note beside the view of `own`, may not stand on: a text, a dimension, or another view with its own.
    fn in_the_way(&self, b: &Box2, own: Face) -> Option<Box2> {
        self.text_at(b).or_else(|| self.views.iter().find(|(f, _, v)| *f != View::Face(own) && !apart(*b, *v)).map(|(.., v)| *v))
    }

    /// Whether box `b`, a text for cut-out `item`, has nothing under it.
    fn is_free(&self, b: &Box2, item: PanelItemId) -> bool {
        self.text_at(b).is_none()
            && !self.solid.any_near(b, |(i, s)| *i != Some(item) && !apart(*b, *s))
            && !self.runs.any_near(b, |r| !apart(*b, *r))
            && !self.leaders.any_near(b, |(p, q)| crosses(*p, *q, b.0, b.1))
    }

    /// Whether `leader` runs through the figures of an overall height.
    fn on_a_height(&self, leader: (Pt, Pt)) -> bool {
        self.heights.iter().any(|h| crosses(leader.0, leader.1, h.0, h.1))
    }

    /// Whether the line from `a` to `b` runs through no device: a cut-out is no obstacle to a leader in a margin.
    fn is_clear_of_devices(&self, a: Pt, b: Pt) -> bool {
        !self.solid.any_along(a, b, |(i, s)| i.is_none() && crosses(a, b, s.0, s.1))
    }

    /// Whether the line from `a` to `b`, the leader of `item`, runs through no device, other hole or text.
    fn is_clear(&self, a: Pt, b: Pt, item: PanelItemId) -> bool {
        !self.solid.any_along(a, b, |(i, s)| *i != Some(item) && crosses(a, b, s.0, s.1))
            && !self.written.any_along(a, b, |w| crosses(a, b, w.0, w.1))
    }

    /// Whether the line from `a` to `b` runs through a view other than `own`.
    fn crosses_view(&self, a: Pt, b: Pt, own: Face) -> bool {
        self.views.iter().any(|(f, v, _)| *f != View::Face(own) && crosses(a, b, v.0, v.1))
    }

    /// The column at `side` of the view of `face`: past its height dimension, as far as the next view beside it or the drawing area's edge.
    fn column(&self, l: &FaceLayout, face: Face, side: Side) -> Option<Column> {
        let (_, own, roomy) = self.views.iter().find(|(f, ..)| *f == View::Face(face))?;
        let gap = l.paper(2.0);
        let level = self.views.iter().filter(|(f, _, v)| *f != View::Face(face) && v.0.y < own.1.y && v.1.y > roomy.0.y).map(|(.., v)| v);
        let (edge, room) = match side {
            Side::Left => {
                let next = level.map(|v| v.1.x).filter(|x| *x <= own.0.x).fold(l.paper(l.area.0), f64::max);
                (roomy.0.x - gap, roomy.0.x - gap - next)
            }
            Side::Right => {
                let next = level.map(|v| v.0.x).filter(|x| *x >= own.1.x).fold(l.paper(l.area.2), f64::min);
                (roomy.1.x + gap, next - roomy.1.x - gap)
            }
        };
        Some(Column { side, edge, width: (room - gap).min(l.paper(NOTE_ROOM - 6.0)) })
    }

    fn add(&mut self, note: &PlacedNote, area: Box2) {
        self.written.insert(area, area);
        if let Some(leader) = note.leader {
            self.leaders.insert(crate::panel::labels::around(&[leader.0, leader.1]), leader);
        }
    }
}

/// Most characters in a line, and most lines, of a note written by its cut-out.
const BY_ITEM: (usize, usize) = (24, 2);

/// The box of `lines` of a note of `plan` that ends at `x` at the left of its item, or starts there at its right, from `top` down.
fn boxed(l: &FaceLayout, plan: &NotePlan, side: Side, x: f64, top: f64, lines: &[String]) -> Box2 {
    let (wide, high) = (wide(lines, plan.height), high(l, plan, lines));
    let x0 = if side == Side::Left { x - wide } else { x };
    (Pt::new(x0, top - high), Pt::new(x0 + wide, top))
}

/// How high `lines` of a note of `plan` are.
fn high(l: &FaceLayout, plan: &NotePlan, lines: &[String]) -> f64 {
    plan.line * lines.len().max(1) as f64 - l.paper(NOTE_LINE)
}

/// Places the short note of each cut-out of `items` by the cut-out, where nothing is in its way. Answers the others.
fn by_item(doc: &Document, enc: &Enclosure, l: &FaceLayout, items: Vec<(Target, Pt)>, ground: &mut Ground, plan: &mut NotePlan) -> Vec<(Target, Pt)> {
    let mut others = Vec::new();
    for (t, middle) in items {
        let is_hole = doc.panel_items().get(&t.item).is_some_and(|it| matches!(it.kind, PanelItemKind::CutOut { .. }));
        let lines = wrap(&t.note, BY_ITEM.0);
        let on = l.box_on_page(t.face, &t.rect).map(|b| grown(&b, l.paper(TICK)));
        let (Some(on), Some(view)) = (on.filter(|_| is_hole && lines.len() <= BY_ITEM.1), l.shown_box(enc, t.face)) else {
            others.push((t, middle));
            continue;
        };
        let (gap, up) = (l.paper(NOTE_OFF), high(l, plan, &lines) / 2.0);
        let level = middle.x - wide(&lines, plan.height) / 2.0;
        let places = [
            (Side::Right, on.1.x + gap, middle.y + up),
            (Side::Left, on.0.x - gap, middle.y + up),
            (Side::Right, level, on.1.y + gap + 2.0 * up),
            (Side::Right, level, on.0.y - gap),
        ];
        // Kept further from everything else than from its own hole.
        let found = places.into_iter().map(|(side, x, top)| (side, x, top, boxed(l, plan, side, x, top, &lines))).find(|(.., b)| {
            let room = grown(b, l.paper(NOTE_OFF + 0.4));
            room.0.x > view.0.x && room.0.y > view.0.y && room.1.x < view.1.x && room.1.y < view.1.y && ground.is_free(&room, t.item)
        });
        match found {
            Some((side, x, top, area)) => {
                let note = PlacedNote { item: t.item, side, x, top, lines, leader: None };
                ground.add(&note, area);
                plan.placed.push(note);
            }
            None => others.push((t, middle)),
        }
    }
    others
}

/// Places `items` on a page of several views, each beside its own view and never past another one.
fn beside_views(enc: &Enclosure, l: &FaceLayout, items: Vec<(Target, Pt)>, mut ground: Ground, plan: &mut NotePlan) {
    let height = plan.height;
    let floor = l.paper(l.area.1);
    for (t, middle) in items {
        let Some((on, view)) = l.box_on_page(t.face, &t.rect).zip(l.shown_box(enc, t.face)) else { continue };
        let left_first = match t.face {
            Face::Plate => true,
            f if is_at_right(f) => false,
            _ => middle.x <= (view.0.x + view.1.x) / 2.0,
        };
        let sides = if left_first { [Side::Left, Side::Right] } else { [Side::Right, Side::Left] };
        let place = |side: Side| {
            let column = ground.column(l, t.face, side)?;
            let lines = column.lines(&t.note, height);
            if wide(&lines, height) > column.width {
                return None;
            }
            let leader = |top: f64| {
                let from = column.start(top, height, l.paper(1.0));
                (from, column.end(from, on, |a, b| ground.is_clear(a, b, t.item)))
            };
            // Level with its item, else as near that as what is in the way of it or its leader allows, under it or over it.
            let (level, tall, gap) = (middle.y + height / 2.0, high(l, plan, &lines), l.paper(NOTE_LINE));
            let past = |up: bool| {
                let mut top = level;
                loop {
                    top = match ground.in_the_way(&boxed(l, plan, side, column.edge, top, &lines), t.face) {
                        Some(w) if up => w.1.y + tall + gap,
                        Some(w) => w.0.y - gap,
                        None if !ground.on_a_height(leader(top)) => break,
                        None if up => top + height / 2.0,
                        None => top - height / 2.0,
                    };
                }
                (top <= l.paper(l.area.3) && top - tall >= floor).then_some(top)
            };
            let top = [past(false), past(true)].into_iter().flatten().min_by(|a, b| (a - level).abs().total_cmp(&(b - level).abs()))?;
            let area = boxed(l, plan, side, column.edge, top, &lines);
            let (from, to) = leader(top);
            (!ground.crosses_view(from, to, t.face)).then(|| {
                let note = PlacedNote { item: t.item, side, x: column.edge, top, lines, leader: Some((from, to)) };
                (ground.is_clear(from, to, t.item), note, area)
            })
        };
        let mut found: Vec<_> = sides.into_iter().filter_map(place).collect();
        let best = found.iter().position(|(clear, ..)| *clear).unwrap_or(0);
        if best < found.len() {
            let (_, note, area) = found.swap_remove(best);
            ground.add(&note, area);
            plan.placed.push(note);
        } else {
            plan.not_shown.push(t.item);
        }
    }
}

/// The notes of panel layout page `page` measured with `look`; `None` when it is not one.
pub fn plan_of(doc: &Document, page: PageId, look: &dyn Look) -> Option<NotePlan> {
    let PageKind::PanelLayout { enclosure, .. } = doc.pages().get(&page)?.kind else { return None };
    let enc: &Enclosure = doc.enclosures().get(&enclosure)?;
    let l = layout(doc, page, enc)?;
    Some(plan(doc, page, enclosure, &l, look.text_style(doc, TextKind::Description).height))
}

/// Every note a panel layout page has no room for, as (item, page), in book order.
pub fn not_shown(doc: &Document, look: &dyn Look) -> Vec<(PanelItemId, PageId)> {
    if doc.panel_items().values().all(|it| it.note.is_none()) {
        return Vec::new();
    }
    doc.page_order()
        .iter()
        .filter_map(|p| plan_of(doc, *p, look).map(|plan| (*p, plan)))
        .flat_map(|(p, plan)| plan.not_shown.into_iter().map(move |i| (i, p)))
        .collect()
}

/// What a command that set a note says about the notes of `e` with no room on their pages: one line each
/// (`The note of rail 2 does not fit page 300A: …`); none when every note prints.
pub fn not_shown_words(doc: &Document, e: EnclosureId, look: &dyn Look) -> Vec<String> {
    let book = ecad_model::document::book::Book::of(doc);
    not_shown(doc, look)
        .into_iter()
        .filter(|(i, _)| doc.panel_items().get(i).is_some_and(|it| it.enclosure == e))
        .map(|(i, p)| {
            let name = doc.panel_items().get(&i).map_or_else(String::new, |it| crate::panel::commands::item_name(doc, i, it));
            format!("The note of the {name} does not fit page {}: it is not printed there. Shorten it or the notes above it.", book.number(doc, p))
        })
        .collect()
}

/// The notes panel layout page `page` has no room for, one line each (`The note of rail 2 does not fit this page: …`);
/// none for another page.
pub fn page_words(doc: &Document, page: PageId, look: &dyn Look) -> Vec<String> {
    let Some(plan) = plan_of(doc, page, look) else { return Vec::new() };
    plan.not_shown
        .into_iter()
        .filter_map(|i| doc.panel_items().get(&i).map(|it| crate::panel::commands::item_name(doc, i, it)))
        .map(|name| format!("The note of the {name} does not fit this page: it is not printed. Shorten it or the notes above it."))
        .collect()
}
/// The page boxes of the texts drafted on `page` (plain text items), measured as the notes are.
pub fn drafted_texts(doc: &Document, page: PageId) -> Vec<(Pt, Pt)> {
    use ecad_model::{ItemKind, TextHAlign, TextVAlign};
    doc.items_on(page)
        .filter_map(|(_, i)| match &i.kind {
            ItemKind::Primitive(ecad_model::Primitive::Text { at, height, rotation, value, halign, valign, .. }) => {
                let w = value.chars().count() as f64 * height * CHAR_WIDTH;
                let x0 = match halign {
                    TextHAlign::Center => -w / 2.0,
                    TextHAlign::Right => -w,
                    TextHAlign::Left => 0.0,
                };
                let y0 = match valign {
                    TextVAlign::Top => -height,
                    TextVAlign::Middle => -height / 2.0,
                    TextVAlign::Bottom | TextVAlign::Baseline => 0.0,
                };
                // The box's corners turned about the alignment point, and the box round them.
                let (s, c) = rotation.0.sin_cos();
                let corners = [(x0, y0), (x0 + w, y0), (x0, y0 + height), (x0 + w, y0 + height)]
                    .map(|(x, y)| Pt::new(at.x + x * c - y * s, at.y + x * s + y * c));
                let lo = corners.iter().fold(Pt::new(f64::INFINITY, f64::INFINITY), |m, p| Pt::new(m.x.min(p.x), m.y.min(p.y)));
                let hi = corners.iter().fold(Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY), |m, p| Pt::new(m.x.max(p.x), m.y.max(p.y)));
                Some((lo, hi))
            }
            _ => None,
        })
        .collect()
}
