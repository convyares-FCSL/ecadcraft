//! A title block laid out on a sheet: where its columns and rows come to stand, and what its texts take from the project.
//!
//! # Semantics
//! - A block is drawn at one size. Its [`Track`]s, the columns from the left and the rows from the bottom, say which parts of it have a size of
//!   their own in the project ([`TrackSize`]), and which one takes what is left of the frame.
//! - [`TitleBlockLayout::fitted`] is the one rule: a point keeps its share of its column and of its row. Where the column that takes what is left
//!   would be narrower than its least width, it goes, with all that lies wholly in it, and the others share the width.
//! - Below a width a block may have another arrangement ([`Narrow`]): boxes of its own, its own height, and its own columns and rows.
//! - A block with no tracks is drawn as it is.
//! - [`Fitted::stored`] is the way back: what is moved on the sheet, in the block's own millimetres.
//!
//! Excluded: drawing, the values of the fields, and the words of a caption.

use serde::{Deserialize, Serialize};

use super::{BlockItem, MAX_COORD_MM, MAX_TABLE_ROWS, MAX_TEXT_MM, MIN_BOX_MM, MIN_TEXT_MM, Rect, RevRows, TextDraw, TitleBlockLayout, is_default};
use crate::{Primitive, Pt};

/// Most columns, or rows, of a block.
pub const MAX_TRACKS: usize = 24;
/// The narrowest a block that takes what is left of the frame gets, in millimetres: on a small sheet with wide margins.
const MIN_WIDTH_MM: f64 = 100.0;
/// Two edges this near each other are one.
pub(super) const NEAR: f64 = 1e-6;

crate::word_enum! {
    /// Where the size of a column or a row comes from.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum TrackSize {
        /// As it is drawn in the block.
        #[default]
        Drawn,
        /// What the others leave of the frame's width, or of the block's height.
        Rest,
        /// The title block's sizes in Settings: of a row,
        TopRow,
        MiddleRow,
        /// and of a column.
        DrawingColumn,
        ProjectColumn,
        RevBox,
    }
}

impl TrackSize {
    /// Whether it is the size of a row in Settings (`Some(true)`), of a column (`Some(false)`), or none of them.
    pub fn is_of_row(self) -> Option<bool> {
        match self {
            TrackSize::Drawn | TrackSize::Rest => None,
            TrackSize::TopRow | TrackSize::MiddleRow => Some(true),
            TrackSize::DrawingColumn | TrackSize::ProjectColumn | TrackSize::RevBox => Some(false),
        }
    }
}

crate::word_enum! {
    /// The text style of a text in a title block, in place of a height of its own.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum BlockText {
        Value,
        Caption,
        Title,
        DrawingNumber,
        PageNumber,
        Revision,
    }
}

/// A column or a row of a block: from `from`, in the block's own millimetres, to the next one or the block's edge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub from: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub size: TrackSize,
    /// The least width of the column that takes what is left: below it, it is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub least: Option<f64>,
}

/// Another arrangement of a block, for a frame narrower than `below` millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Narrow {
    pub below: f64,
    /// Its boxes. It has no narrower one of its own.
    pub block: Box<TitleBlockLayout>,
}

/// What a block takes from the sheet and the project when it is laid out.
pub struct Fit<'a> {
    /// The width of the frame, in millimetres.
    pub width: f64,
    /// A size in Settings, in millimetres; asked for no other than those.
    pub length: &'a dyn Fn(TrackSize) -> f64,
    /// The height of a text style, in millimetres, and whether it is bold.
    pub text: &'a dyn Fn(BlockText) -> (f64, bool),
    /// The rows of a revision table that takes them from Settings.
    pub revision_rows: u8,
}

/// A block laid out on a sheet: boxes and heights in millimetres, and no column, row or text style that is still to be worked out.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    pub layout: TitleBlockLayout,
    /// The number each of its items has in the arrangement it is of.
    pub from: Vec<usize>,
    /// Whether that is the block's arrangement for narrow sheets.
    pub narrow: bool,
    /// Where each of its columns, and of its rows, stands.
    pub columns: Vec<Span>,
    pub rows: Vec<Span>,
}

/// A column or a row of a block on a sheet, each from one edge to the other, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    /// In the block as it is stored.
    pub drawn: (f64, f64),
    /// On the sheet.
    pub now: (f64, f64),
    /// The size it has where there is room for it; none for the one that takes what is left.
    pub asks: Option<f64>,
}

impl Span {
    /// Its size on the sheet.
    pub fn size(&self) -> f64 {
        self.now.1 - self.now.0
    }

    /// Whether there is no room for it, so that it is left out.
    pub fn is_out(&self) -> bool {
        self.size() <= 0.0
    }
}

/// The spans of `tracks` over `drawn` millimetres, with `room` for them all; none for a block that has no tracks there.
fn spans(tracks: &[Track], drawn: f64, room: f64, length: &dyn Fn(TrackSize) -> f64) -> Vec<Span> {
    let to = tracks.iter().skip(1).map(|t| t.from).chain([drawn]);
    let ends: Vec<(f64, f64)> = tracks.iter().map(|t| t.from).zip(to).collect();
    let size = |(t, (a, b)): (&Track, &(f64, f64))| match t.size {
        TrackSize::Drawn => Some(b - a),
        TrackSize::Rest => None,
        said => Some(length(said)).filter(|l| l.is_finite() && *l > 0.0).or(Some(b - a)),
    };
    let sizes: Vec<Option<f64>> = tracks.iter().zip(&ends).map(size).collect();
    let others: f64 = sizes.iter().flatten().sum();
    let (rest, share) = match tracks.iter().find(|t| t.size == TrackSize::Rest) {
        // The column that takes what is left goes, and the others share the width.
        Some(t) if room - others < t.least.unwrap_or(0.0) && others > 0.0 => (0.0, room / others),
        Some(_) => (room - others, 1.0),
        None => (0.0, 1.0),
    };
    let mut at = 0.0;
    let place = |(drawn, size): ((f64, f64), Option<f64>)| {
        let from = at;
        at += size.map_or(rest, |s| s * share);
        Span { drawn, now: (from, at), asks: size }
    };
    ends.into_iter().zip(sizes).map(place).collect()
}

/// Where the point `p` of an axis comes to stand.
pub(super) fn moved(spans: &[Span], p: f64) -> f64 {
    let Some(s) = spans.iter().find(|s| p <= s.drawn.1 + NEAR).or(spans.last()) else { return p };
    let ((a, b), (c, d)) = (s.drawn, s.now);
    let by = (d - c) / (b - a);
    // A column as wide as it is drawn only moves, with no figure made less exact.
    if (by - 1.0).abs() < 1e-12 { c + (p - a) } else { c + (p - a) * by }
}

/// The point of the block that stands at `p`: [`moved`] the other way, to a thousandth of a millimetre.
fn back(spans: &[Span], p: f64) -> f64 {
    let shown = || spans.iter().filter(|s| !s.is_out());
    let Some(s) = shown().find(|s| p <= s.now.1 + NEAR).or_else(|| shown().next_back()) else { return p };
    let ((a, b), (c, d)) = (s.drawn, s.now);
    let at = a + (p - c) * ((b - a) / (d - c));
    (at * 1000.0).round() / 1000.0
}

/// Whether what runs from `lo` to `hi` lies wholly in a track that was left out. What only stands on its edge does not.
fn gone(spans: &[Span], lo: f64, hi: f64) -> bool {
    let out = |s: &Span| s.is_out() && lo >= s.drawn.0 - NEAR && hi <= s.drawn.1 + NEAR && lo < s.drawn.1 - NEAR && hi > s.drawn.0 + NEAR;
    spans.iter().any(out)
}

impl TitleBlockLayout {
    /// The arrangement for a frame `width` millimetres wide.
    pub fn arrangement(&self, width: f64) -> &TitleBlockLayout {
        self.narrow.as_ref().filter(|n| width < n.below).map_or(self, |n| &n.block)
    }

    /// Whether it takes what is left of the frame's width, so that it is as wide as the frame.
    pub fn spans_the_frame(&self) -> bool {
        self.tracks_ok() && self.columns.iter().any(|t| t.size == TrackSize::Rest)
    }

    /// Whether its columns and rows keep their rules ([`Self::check`]); one that does not is drawn with none.
    pub(super) fn tracks_ok(&self) -> bool {
        self.track_fault().is_none()
    }

    /// The rule its columns or rows break, in words.
    pub(super) fn track_fault(&self) -> Option<String> {
        let one = |tracks: &[Track], all: f64, rows: bool| {
            let what = if rows { "row" } else { "column" };
            let ends = tracks.iter().skip(1).map(|t| t.from).chain([all]);
            if tracks.len() > MAX_TRACKS {
                return Some(format!("A block has at most {MAX_TRACKS} {what}s."));
            }
            if tracks.first().is_some_and(|t| t.from != 0.0) || !tracks.iter().zip(ends).all(|(t, to)| to - t.from >= MIN_BOX_MM) {
                return Some(format!("The first {what} starts at 0, and each is at least {MIN_BOX_MM} mm, inside the block."));
            }
            let rest = tracks.iter().filter(|t| t.size == TrackSize::Rest).count();
            if rest > 1 {
                return Some(format!("Only one {what} takes what is left."));
            }
            if let Some(t) = tracks.iter().find(|t| t.size.is_of_row().is_some_and(|of_row| of_row != rows)) {
                return Some(format!("{} is not the size of a {what}.", crate::Word::word(t.size)));
            }
            if rows && rest == 0 && tracks.iter().any(|t| t.size != TrackSize::Drawn) {
                return Some("One row takes what is left, when another has its height from Settings.".to_string());
            }
            let least =
                |t: &Track| t.least.is_none_or(|l| !rows && t.size == TrackSize::Rest && l.is_finite() && (MIN_BOX_MM..=MAX_COORD_MM).contains(&l));
            (!tracks.iter().all(least)).then(|| "Only the column that takes what is left has a least width.".to_string())
        };
        one(&self.columns, self.size.0, false).or_else(|| one(&self.rows, self.size.1, true))
    }

    /// The block as it is on a sheet: its arrangement for the frame's width, with each column, row, text and table worked out.
    #[must_use]
    pub fn fitted(&self, fit: &Fit<'_>) -> Fitted {
        let of = self.arrangement(fit.width);
        let none = Vec::new();
        let (columns, rows) = if of.tracks_ok() { (&of.columns, &of.rows) } else { (&none, &none) };
        let room = if fit.width.is_finite() { fit.width.max(MIN_WIDTH_MM) } else { of.size.0 };
        let (xs, ys) = (spans(columns, of.size.0, room, fit.length), spans(rows, of.size.1, of.size.1, fit.length));
        let stays = |i: &BlockItem| i.bounds().is_none_or(|b| !gone(&xs, b.x, b.right()) && !gone(&ys, b.y, b.top()));
        let mut from = Vec::with_capacity(of.items.len());
        let mut items = Vec::with_capacity(of.items.len());
        for (i, item) in of.items.iter().enumerate().filter(|(_, i)| stays(i)) {
            let mut item = item.clone();
            item.place(|p| moved(&xs, p), |p| moved(&ys, p));
            item.settle(fit);
            from.push(i);
            items.push(item);
        }
        let end = |s: &[Span], drawn: f64| s.last().map_or(drawn, |s| s.now.1);
        let size = (end(&xs, of.size.0), end(&ys, of.size.1));
        let layout = TitleBlockLayout { size, items, ..TitleBlockLayout::default() };
        Fitted { layout, from, narrow: !std::ptr::eq(of, self), columns: xs, rows: ys }
    }
}

impl Fitted {
    /// `item`, whose points are where they stand on the sheet, with them in the block's own millimetres. A point that is still where that of
    /// `was` stands, the item as it is stored, keeps its figures.
    #[must_use]
    pub fn stored(&self, mut item: BlockItem, was: Option<&BlockItem>) -> BlockItem {
        let (xs, ys) = was.map(BlockItem::points).unwrap_or_default();
        let on = |spans: &[Span], kept: &[f64], p: f64| {
            let still = kept.iter().find(|k| (moved(spans, **k) - p).abs() < NEAR);
            still.copied().unwrap_or_else(|| back(spans, p))
        };
        item.place(|p| on(&self.columns, &xs, p), |p| on(&self.rows, &ys, p));
        item
    }

    /// The point `at` of the sheet, across for `axis` columns and up for rows, in the block's own millimetres.
    pub fn edge_at(&self, axis: super::Axis, at: f64) -> f64 {
        match axis {
            super::Axis::Columns => back(&self.columns, at),
            super::Axis::Rows => back(&self.rows, at),
        }
    }

    /// The place in [`Self::layout`] of item `stored` of the arrangement, unless it is left out.
    pub fn place_of(&self, stored: usize) -> Option<usize> {
        self.from.iter().position(|i| *i == stored)
    }
}

impl BlockItem {
    /// Where its points are, across and up.
    fn points(&self) -> (Vec<f64>, Vec<f64>) {
        let seen = (std::cell::RefCell::new(Vec::new()), std::cell::RefCell::new(Vec::new()));
        let note = |of: &std::cell::RefCell<Vec<f64>>, p: f64| {
            of.borrow_mut().push(p);
            p
        };
        self.clone().place(|p| note(&seen.0, p), |p| note(&seen.1, p));
        (seen.0.take(), seen.1.take())
    }

    /// Moves each of its points, across by `x` and up by `y`. The radius of an arc stays.
    pub(super) fn place(&mut self, x: impl Fn(f64) -> f64, y: impl Fn(f64) -> f64) {
        let point = |p: &mut Pt| *p = Pt::new(x(p.x), y(p.y));
        match self {
            BlockItem::Line { a, b, .. } => (*a, *b) = ((x(a.0), y(a.1)), (x(b.0), y(b.1))),
            BlockItem::Shape { shape, .. } => match shape {
                Primitive::Line { a, b } => [a, b].into_iter().for_each(point),
                Primitive::Polyline { vertices, .. } => vertices.iter_mut().for_each(point),
                Primitive::Arc { center, .. } | Primitive::Circle { center, .. } => point(center),
                Primitive::Text { at, .. } | Primitive::Point { at } => point(at),
            },
            BlockItem::Text { at, .. } | BlockItem::Field { at, .. } | BlockItem::RevTable { at, .. } | BlockItem::Logo { at, .. } => {
                let (left, low) = (x(at.x), y(at.y));
                *at = Rect::new(left, low, x(at.right()) - left, y(at.top()) - low);
            }
        }
    }

    /// Gives its text the height of its text style, and its table the rows of Settings.
    fn settle(&mut self, fit: &Fit<'_>) {
        match self {
            BlockItem::Text { draw, .. } | BlockItem::Field { draw, .. } => draw.settle(fit.text),
            BlockItem::RevTable { rows, .. } if *rows == RevRows::Settings => *rows = RevRows::Count(fit.revision_rows.clamp(1, MAX_TABLE_ROWS)),
            BlockItem::RevTable { .. } | BlockItem::Line { .. } | BlockItem::Shape { .. } | BlockItem::Logo { .. } => {}
        }
    }
}

impl TextDraw {
    /// Gives it the height and the weight of its text style, when it has one.
    pub fn settle(&mut self, text: impl Fn(BlockText) -> (f64, bool)) {
        let Some((mm, bold)) = self.style.take().map(text) else { return };
        // A text style has bounds of its own; a block keeps its own.
        let mm = if mm.is_finite() { mm.clamp(MIN_TEXT_MM, MAX_TEXT_MM) } else { MIN_TEXT_MM };
        (self.size, self.bold) = ((mm * 100.0).round() / 100.0, bold);
    }
}
