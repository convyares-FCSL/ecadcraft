//! The notes a panel layout view prints in its side column: where each goes, and which do not fit.
//!
//! # Semantics
//! - A view prints the note of each item it shows that has one (a rail, trunking run, cut-out or busbar on its face,
//!   inside its window): right-aligned in the side column, its first line level with the item's left edge, with a
//!   leader to it. Notes never overlap: top down, each starts level with its item or under the note above it.
//! - Notes come first in the column; the cable-entry list fills the room below the lowest note.
//! - A note that would run below the drawing area does not print. It is never dropped silently: the commands that set
//!   a note say so in their result ([`not_shown_words`]) and Checks lists it, page by page ([`not_shown`]).
//! - Lines wrap at spaces to the column's width, a character counted as [`CHAR_WIDTH`] of the text's height.

use ecad_model::look::{Look, TextKind};
use ecad_model::{Document, Enclosure, EnclosureId, PageId, PageKind, PanelItemId, Pt};

use crate::panel::geometry::item_rect;
use crate::panel::layout::{FaceLayout, NOTE_ROOM, layout};

/// Paper millimetres between a note's lines and between notes.
pub const NOTE_LINE: f64 = 1.5;
/// A character's width as a share of the text's height, for wrapping.
pub const CHAR_WIDTH: f64 = 0.62;

/// One note as a view prints it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedNote {
    pub item: PanelItemId,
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
    /// The column's right edge, page units.
    pub right: f64,
    /// The text's height and one line's pitch, page units.
    pub height: f64,
    pub line: f64,
}

impl NotePlan {
    /// The bottom of the lowest note printed, page units; `None` with none.
    pub fn bottom(&self) -> Option<f64> {
        self.placed.iter().map(|n| n.top - self.line * n.lines.len() as f64).reduce(f64::min)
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

/// The notes of enclosure `e` on the view laid out as `l`, with text `height` high (page units).
pub fn plan(doc: &Document, e: EnclosureId, l: &FaceLayout, height: f64) -> NotePlan {
    let Some(right) = l.column_right() else { return NotePlan::default() };
    let line = height + l.paper(NOTE_LINE);
    let mut plan = NotePlan { right, height, line, ..NotePlan::default() };
    // Characters a line holds: the column's width over a character's.
    let width = ((l.paper(NOTE_ROOM - 6.0)) / (height * CHAR_WIDTH)).floor().max(10.0) as usize;
    let mut items: Vec<(PanelItemId, Pt, String)> = doc
        .panel_items()
        .iter()
        .filter(|(_, it)| it.enclosure == e)
        .filter_map(|(id, it)| {
            let note = it.note.as_ref()?;
            let r = item_rect(&it.kind).or_else(|| crate::panel::busbar_span(doc, it).map(|s| s.over))?;
            let anchor = ecad_model::objects::panel::FacePt::new(r.x0, (r.y0 + r.y1) / 2.0);
            if l.window.is_some_and(|w| w.face != it.face || anchor.x.0 < w.lo.x.0 || anchor.y.0 < w.lo.y.0 || anchor.y.0 > w.hi.y.0) {
                return None;
            }
            Some((*id, l.to_page(it.face, anchor)?, note.as_str().to_string()))
        })
        .collect();
    items.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
    let floor = l.paper(l.area.1);
    let mut next = f64::INFINITY;
    for (item, anchor, note) in items {
        let lines = wrap(&note, width);
        let top = (anchor.y + height / 2.0).min(next);
        if top - line * (lines.len() as f64) < floor {
            plan.not_shown.push(item);
            continue;
        }
        next = top - line * lines.len() as f64 - l.paper(NOTE_LINE);
        plan.placed.push(PlacedNote { item, anchor, top, lines });
    }
    plan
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
