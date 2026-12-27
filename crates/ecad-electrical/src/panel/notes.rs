//! The notes a panel layout view prints beside it: which margin each goes in, where, and which do not fit.
//!
//! # Semantics
//! - A view prints the note of each item it shows that has one (a rail, trunking run, cut-out or busbar on its face,
//!   any part of it inside its window), with a leader to the shown part of the item ([`targets`]).
//! - A trunking run's note also prints on a view that does not show that run but shows another run of the same size
//!   with no note of its own (`ALL TRUNKING 50x75 SLOTTED` on every page with trunking): its leader goes to that run.
//! - Each note goes in the margin nearer its item: on a view of one face, left of the window when the item's shown part
//!   is nearer the window's left edge (or as near), else right of it ([`Side`]). A page of several views prints them at the
//!   left, but those of the views at the right of the door ([`is_at_right`]), whose leaders would cross the door, at the right.
//! - A left note is right-aligned in the left column, a right note left-aligned in the right column, its first line
//!   level with the item's middle, its leader to the item's near edge. Notes in one column never overlap: top down,
//!   each starts level with its item or under the note above it. A note pushed down so its leader would run through a
//!   device leads to the point of the item's near edge level with it instead.
//! - Notes come first in the left column; the cable-entry list fills the room below the lowest one.
//! - A note that would run below the drawing area does not print. It is never dropped silently: the commands that set
//!   a note say so in their result ([`not_shown_words`]) and Checks lists it, page by page ([`not_shown`]).
//! - Lines wrap at spaces to the column's width, a character counted as [`CHAR_WIDTH`] of the text's height.

use ecad_model::look::{Look, TextKind};
use ecad_model::objects::panel::{FacePt, PanelView};
use ecad_model::{Document, Enclosure, EnclosureId, Face, PageId, PageKind, PanelItemId, PanelItemKind, Pt};

use crate::panel::geometry::{Rect, item_rect};
use crate::panel::layout::{FaceLayout, Window, layout};

/// Paper millimetres between a note's lines and between notes.
pub const NOTE_LINE: f64 = 1.5;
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
    pub side: Side,
    /// The point on the item the leader goes to, page units.
    pub anchor: Pt,
    /// The top of its first line, page units.
    pub top: f64,
    pub lines: Vec<String>,
}

/// The notes of one view: those it prints and those that do not fit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NotePlan {
    pub placed: Vec<PlacedNote>,
    /// Items whose note the view should print but has no room for, top down.
    pub not_shown: Vec<PanelItemId>,
    /// The left column's right edge, page units.
    pub right: f64,
    /// The right column's left edge, page units.
    pub left: Option<f64>,
    /// The text's height and one line's pitch, page units.
    pub height: f64,
    /// The room between a column and the start of a leader, page units.
    pub gap: f64,
    pub line: f64,
}

impl NotePlan {
    /// The bottom of the lowest note printed in the left column, page units; `None` with none.
    pub fn bottom(&self) -> Option<f64> {
        self.placed.iter().filter(|n| n.side == Side::Left).map(|n| n.top - self.line * n.lines.len() as f64).reduce(f64::min)
    }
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

/// The notes of enclosure `e` a page prints, with the part of an item each leads to and its margin: `view` what the page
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
            None if is_at_right(it.face) => Side::Right,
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

/// The notes of enclosure `e` on the view laid out as `l`, with text `height` high (page units).
pub fn plan(doc: &Document, e: EnclosureId, l: &FaceLayout, height: f64) -> NotePlan {
    let Some(enc) = doc.enclosures().get(&e) else { return NotePlan::default() };
    let Some(right) = l.column_right(enc) else { return NotePlan::default() };
    let line = height + l.paper(NOTE_LINE);
    let mut plan = NotePlan { right, left: l.column_left(enc), height, gap: l.paper(1.0), line, ..NotePlan::default() };
    // Characters a line holds: the column's width over a character's.
    let width = |left: bool| (l.column_width(enc, left) / (height * CHAR_WIDTH)).floor().max(10.0) as usize;
    // The devices a leader must not run through, page units.
    let devices: Vec<(Pt, Pt)> = crate::panel::footprints(doc, e)
        .iter()
        .filter_map(|f| {
            let a = crate::panel::footprint_area(doc, f);
            Some((l.to_page(f.place.face, FacePt::new(a.x0, a.y0))?, l.to_page(f.place.face, FacePt::new(a.x1, a.y1))?))
        })
        .collect();
    let mut items: Vec<(Target, Pt)> = targets(doc, e, &l.view, l.shown)
        .into_iter()
        .filter_map(|t| {
            let x = if t.side == Side::Left { t.rect.x0 } else { t.rect.x1 };
            let mid = l.to_page(t.face, FacePt::new(x, (t.rect.y0 + t.rect.y1) / 2.0))?;
            Some((t, mid))
        })
        .collect();
    items.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
    let floor = l.paper(l.area.1);
    let (mut next_left, mut next_right) = (f64::INFINITY, f64::INFINITY);
    for (t, mid) in items {
        let (side, next) = match (t.side, plan.left) {
            (Side::Right, Some(_)) => (Side::Right, &mut next_right),
            _ => (Side::Left, &mut next_left),
        };
        let lines = wrap(&t.note, width(side == Side::Left));
        let top = (mid.y + height / 2.0).min(*next);
        if top - line * (lines.len() as f64) < floor {
            plan.not_shown.push(t.item);
            continue;
        }
        *next = top - line * lines.len() as f64 - l.paper(NOTE_LINE);
        // The leader starts beside the first line; pushed down, it leads level with the note when the straight way
        // runs through a device.
        let from = leader_start(&plan, side, top);
        let mut anchor = mid;
        if devices.iter().any(|(lo, hi)| crosses(from, anchor, *lo, *hi)) {
            let edge = (l.to_page(t.face, FacePt::new(0.0, t.rect.y0)), l.to_page(t.face, FacePt::new(0.0, t.rect.y1)));
            if let (Some(lo), Some(hi)) = edge {
                let level = Pt::new(mid.x, from.y.clamp(lo.y.min(hi.y), lo.y.max(hi.y)));
                if !devices.iter().any(|(a, b)| crosses(from, level, *a, *b)) {
                    anchor = level;
                }
            }
        }
        plan.placed.push(PlacedNote { item: t.item, side, anchor, top, lines });
    }
    plan
}

/// Where the leader of a note whose first line's top is `top` starts, page units: just past the column's edge facing
/// the view, level with the middle of that line.
pub fn leader_start(plan: &NotePlan, side: Side, top: f64) -> Pt {
    let gap = plan.gap;
    let y = top - plan.height / 2.0;
    match (side, plan.left) {
        (Side::Right, Some(x)) => Pt::new(x - gap, y),
        _ => Pt::new(plan.right + gap, y),
    }
}

/// The notes of panel layout page `page` measured with `look`; `None` when it is not one.
pub fn plan_of(doc: &Document, page: PageId, look: &dyn Look) -> Option<NotePlan> {
    let PageKind::PanelLayout { enclosure, .. } = doc.pages().get(&page)?.kind else { return None };
    let enc: &Enclosure = doc.enclosures().get(&enclosure)?;
    let l = layout(doc, page, enc)?;
    Some(plan(doc, enclosure, &l, look.text_style(doc, TextKind::Description).height))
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
