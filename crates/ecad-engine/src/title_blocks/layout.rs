//! A frame and its title block as parts: the border with zones and centre
//! marks, then the block's items in drawing order.
//!
//! Coordinates here are paper millimetres from the paper's bottom-left corner; [`Pen`] scales them
//! to drawing units. Drawing never fails: items breaking a bound are skipped
//! ([`TitleBlockLayout::usable`]), values longer than their box are narrowed, then cut with `…`
//! (the `fit` rule), and the cut fields are reported ([`Drawn::cut`]).

use ecad_canvas::doc::{EntityKind, HAlign, Text, VAlign};
use ecad_canvas::geom::Vec3;
use ecad_model::document::sheet::{Grid, Margins};
use ecad_model::objects::title_block::{Align, BlockItem, Ink, LineWeight, Newest, Rect, RevRows, TextDraw as ItemDraw, TitleBlockLayout};
use ecad_model::{LengthUnit, Primitive, Pt};

use crate::convert::kind_for_primitive;
use crate::pages::frame::Part;
use ecad_electrical::pages::frames::FRAME_ACI;
use ecad_electrical::pages::frames::FrameInput;
use ecad_electrical::pages::frames::LABEL_ACI;
use ecad_electrical::pages::frames::LAYER;
use ecad_model::look::TextDraw;

/// `ecad.title-red`: ACI 1, red (a field's Red colour; house style: the status).
pub const RED_ACI: u8 = 1;
/// How far a zone tick reaches into the margin, mm.
pub(crate) const TICK_MM: f64 = 3.0;
use ecad_electrical::title_blocks::{INSET_MM, caption_room};
/// The most of a revision row its text may fill: a fit bound (it keeps a large `TitleValue` style
/// inside the row), not a text size.
pub(crate) const ROW_FILL: f64 = 0.7;

/// Draws in paper millimetres (origin at the paper's bottom-left corner).
pub struct Pen {
    /// Millimetres to drawing units.
    pub k: f64,
    /// Added to every x, mm (a generated page's later sheets).
    pub dx: f64,
    pub out: Vec<Part>,
}

impl Pen {
    pub fn new(k: f64) -> Pen {
        Pen { k, dx: 0.0, out: Vec::new() }
    }

    fn p(&self, x: f64, y: f64) -> Pt {
        Pt::new((x + self.dx) * self.k, y * self.k)
    }

    pub fn line(&mut self, a: (f64, f64), b: (f64, f64), weight: u16, aci: Option<u8>) {
        let kind = kind_for_primitive(&Primitive::Line { a: self.p(a.0, a.1), b: self.p(b.0, b.1) });
        self.out.push(Part::new(kind, Some(weight), aci, LAYER));
    }

    pub fn rect(&mut self, a: (f64, f64), b: (f64, f64), weight: u16, aci: Option<u8>) {
        let v = vec![self.p(a.0, a.1), self.p(b.0, a.1), self.p(b.0, b.1), self.p(a.0, b.1)];
        let kind = kind_for_primitive(&Primitive::Polyline { vertices: v, closed: true, bulges: ecad_model::Bulges::STRAIGHT });
        self.out.push(Part::new(kind, Some(weight), aci, LAYER));
    }

    /// Text at `at`, aligned, fitted into `room` mm when given. Returns whether it was cut.
    pub fn text(&mut self, at: (f64, f64), draw: TextDraw, value: &str, align: (HAlign, VAlign), aci: Option<u8>, room: Option<f64>) -> bool {
        if value.is_empty() || !(draw.mm.is_finite() && draw.mm > 0.0) {
            return false;
        }
        let (shown, wf) = ecad_electrical::pages::frames::fit(value, draw.mm, room);
        let cut = shown.ends_with('…') && !value.ends_with('…');
        self.letters(at, draw, shown, wf, align, aci);
        cut
    }

    /// `shown` at `at`, its letters `wf` times as wide as their font's.
    fn letters(&mut self, at: (f64, f64), draw: TextDraw, shown: String, wf: f64, align: (HAlign, VAlign), aci: Option<u8>) {
        let at = self.p(at.0, at.1);
        let pt = Vec3::new(at.x, at.y, 0.0);
        let left_base = matches!(align, (HAlign::Left, VAlign::Baseline));
        let kind = EntityKind::Text(Text {
            insert: pt,
            align_pt: if left_base { None } else { Some(pt) },
            height: draw.mm * self.k,
            value: shown,
            rotation: 0.0,
            width_factor: wf,
            oblique: 0.0,
            style: draw.style.into(),
            halign: align.0,
            valign: align.1,
            backwards: false,
            upside_down: false,
        });
        self.out.push(Part::new(kind, draw.weight, aci, LAYER));
    }

    /// `image` in the middle of the block's box `r`, as large as fits with its shape kept. Its file is read when it is drawn.
    fn picture(&mut self, image: &ecad_model::Image, r: Rect, origin: (f64, f64)) {
        let [w, h] = ecad_electrical::images::fitted(image, r.w, r.h);
        let at = self.p(origin.0 + r.x + r.w / 2.0, origin.1 + r.y + r.h / 2.0);
        let upright = ecad_model::objects::panel::QuarterTurn::R0;
        let picture = crate::images::draw::picture(image, None, at, [w * self.k, h * self.k], upright);
        self.out.push(Part::new(EntityKind::Picture(picture), None, None, LAYER));
    }

    /// A primitive already in drawing units.
    fn prim(&mut self, p: &Primitive, weight: u16) {
        let weight = match p {
            Primitive::Text { .. } => None,
            _ => Some(weight),
        };
        self.out.push(Part::new(kind_for_primitive(p), weight, None, LAYER));
    }
}

/// What drawing a block found: the items skipped (bounds, unknown kinds) and the fields whose
/// values were cut, by item index.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawn {
    pub skipped: usize,
    pub cut: Vec<usize>,
}

/// The border of the frame `input` describes: the paper edge, the frame, zones
/// labelled on all four sides, centre marks.
pub fn border(pen: &mut Pen, input: &FrameInput) {
    let s = input.sheet;
    let m = input.draw.margins;
    let grid = Grid::with_layout(s, LengthUnit::Millimetre, m, ecad_model::document::sheet::Corner::TopLeft);
    let (w, h) = (f64::from(s.width), f64::from(s.height));
    let (l, r, b, t) = (m.left, w - m.right, m.bottom, h - m.top);
    let (border, inner) = (input.draw.border, input.draw.inner);
    let ml = (HAlign::Middle, VAlign::Middle);
    pen.rect((0.0, 0.0), (w, h), inner, Some(LABEL_ACI));
    pen.rect((l, b), (r, t), border, None);
    let (cw, rh) = (grid.column_width(), grid.row_height());
    // A page type with zones off: no ticks and no labels, whatever the frame says.
    let (columns, rows) = if input.draw.zones { (s.columns, s.rows) } else { (0, 0) };
    for ci in 0..columns {
        let x0 = l + f64::from(ci) * cw;
        if ci > 0 {
            pen.line((x0, t), (x0, t + TICK_MM.min(m.top)), inner, None);
            pen.line((x0, b), (x0, b - TICK_MM.min(m.bottom)), inner, None);
        }
        if input.draw.grid_labels {
            let label = grid.column_label(grid.column_number(ci));
            pen.text((x0 + cw / 2.0, t + m.top / 2.0), input.text.grid, &label, ml, None, None);
            pen.text((x0 + cw / 2.0, b - m.bottom / 2.0), input.text.grid, &label, ml, None, None);
        }
    }
    for ri in 0..rows {
        let y1 = t - f64::from(ri) * rh;
        if ri > 0 {
            pen.line((l, y1), (l - TICK_MM.min(m.left), y1), inner, None);
            pen.line((r, y1), (r + TICK_MM.min(m.right), y1), inner, None);
        }
        if input.draw.grid_labels {
            let label = grid.row_label(grid.row_number(ri));
            pen.text((l - m.left / 2.0, y1 - rh / 2.0), input.text.grid, &label, ml, None, None);
            pen.text((r + m.right / 2.0, y1 - rh / 2.0), input.text.grid, &label, ml, None, None);
        }
    }
    if input.draw.centre_marks {
        // From the frame to just short of the paper edge, at the middle of each side.
        let (cx, cy) = ((l + r) / 2.0, (b + t) / 2.0);
        let reach = |margin: f64| (margin - 1.0).max(0.0);
        pen.line((cx, t), (cx, t + reach(m.top)), border, None);
        pen.line((cx, b), (cx, b - reach(m.bottom)), border, None);
        pen.line((l, cy), (l - reach(m.left), cy), border, None);
        pen.line((r, cy), (r + reach(m.right), cy), border, None);
    }
}

/// How much of the frame's diagonal the watermark runs along, at most.
const WATERMARK_RUN: f64 = 0.6;

/// The words across a page that is not released, along the frame's diagonal. Drawn first: everything lies on top of it.
pub(crate) fn watermark(pen: &mut Pen, input: &FrameInput) {
    let Some(words) = &input.watermark else { return };
    let (s, m) = (input.sheet, input.draw.margins);
    let (w, h) = (f64::from(s.width) - m.left - m.right, f64::from(s.height) - m.bottom - m.top);
    let mm = (w.min(h) * input.watermark_height).min(w.hypot(h) * WATERMARK_RUN / ecad_electrical::pages::frames::wide(words, 1.0));
    let from = pen.out.len();
    pen.text(
        (m.left + w / 2.0, m.bottom + h / 2.0),
        TextDraw { mm, weight: None, ..input.text.value },
        words,
        (HAlign::Middle, VAlign::Middle),
        None,
        None,
    );
    for p in pen.out.iter_mut().skip(from) {
        p.watermark = true;
        if let EntityKind::Text(t) = &mut p.kind {
            t.rotation = h.atan2(w);
        }
    }
}

/// The triangle of each revision cloud, its rev in it.
pub(crate) fn clouds(pen: &mut Pen, input: &FrameInput) {
    let k = pen.k;
    for t in &input.clouds {
        let from = pen.out.len();
        let [a, b, c] = t.corners.map(|p| (p.x / k, p.y / k));
        for (p, q) in [(a, b), (b, c), (c, a)] {
            pen.line(p, q, input.thin, Some(FRAME_ACI));
        }
        pen.text((t.at.x / k, t.at.y / k), input.text.value, &t.rev, (HAlign::Center, VAlign::Middle), None, None);
        for p in pen.out.iter_mut().skip(from) {
            p.cloud = Some(t.item);
        }
    }
}

/// The height of the print date, mm, where the margin holds it.
const PRINTED_MM: f64 = 2.0;

/// The day the page is printed, in the bottom margin at its right, between the last column's name and the corner.
pub(crate) fn printed(pen: &mut Pen, input: &FrameInput) {
    let Some(words) = &input.printed else { return };
    let (s, m) = (input.sheet, input.draw.margins);
    let grid = Grid::with_layout(s, LengthUnit::Millimetre, m, ecad_model::document::sheet::Corner::TopLeft);
    let named = input.draw.zones && input.draw.grid_labels && s.columns > 0;
    let across = f64::from(s.width) - m.left - m.right;
    let room = if named { grid.column_width() / 2.0 - input.text.grid.mm } else { across / 2.0 };
    // Small enough to be read whole: a date cut short says nothing.
    let mm = PRINTED_MM.min(m.bottom * 0.8).min(room / ecad_electrical::pages::frames::wide(words, 1.0));
    let at = (f64::from(s.width) - m.right, m.bottom / 2.0);
    pen.text(at, TextDraw { mm, ..input.text.caption }, words, (HAlign::Right, VAlign::Middle), None, None);
}

/// Where a block's bottom-left corner sits on the paper (mm): the frame's bottom-left for a
/// built-in stretched across the frame, else against the frame's bottom-right corner.
pub(crate) fn block_origin(input: &FrameInput, layout: &TitleBlockLayout) -> (f64, f64) {
    let m: Margins = input.draw.margins;
    let right = f64::from(input.sheet.width) - m.right;
    let w = if layout.size.0.is_finite() { layout.size.0 } else { 0.0 };
    (right - w, m.bottom)
}

/// The style a block item's text is drawn with: the frame's main style for bold, its value style
/// otherwise, at the item's size.
pub(crate) fn text_draw(input: &FrameInput, draw: &ItemDraw) -> TextDraw {
    let base = if draw.bold { input.text.main } else { input.text.value };
    TextDraw { mm: draw.size, style: base.style, weight: if draw.bold { base.weight.or(input.text.bold_weight) } else { None } }
}

/// Draw `layout`'s items with the block's bottom-left corner at `origin` (paper mm).
pub fn block(pen: &mut Pen, input: &FrameInput, layout: &TitleBlockLayout, origin: (f64, f64)) -> Drawn {
    let (usable, skipped) = layout.usable();
    let mut drawn = Drawn { skipped: skipped.items, cut: Vec::new() };
    let (ox, oy) = origin;
    let at = |x: f64, y: f64| (ox + x, oy + y);
    let tl = (HAlign::Left, VAlign::Top);
    for i in usable {
        let Some(item) = layout.items.get(i) else { continue };
        let wide = |weight: &LineWeight| match weight {
            LineWeight::Thin => input.block.inner,
            LineWeight::Thick => input.block.border,
        };
        match item {
            BlockItem::Line { a, b, weight } => pen.line(at(a.0, a.1), at(b.0, b.1), wide(weight), None),
            BlockItem::Shape { shape, weight } => {
                let to = Pt::new(ox + pen.dx, oy);
                pen.prim(&ecad_model::geometry::geom::place(shape, Pt::new(0.0, 0.0), 1.0, to, pen.k), wide(weight));
            }
            BlockItem::Text { at: r, text, draw } => {
                let cut = value_text(pen, input, (i, *r), origin, text, draw, 0.0);
                if cut {
                    drawn.cut.push(i);
                }
            }
            BlockItem::Field { at: r, bind, label, draw, if_empty, .. } => {
                if let Some(l) = label.as_deref().filter(|l| !l.is_empty()) {
                    pen.text(at(r.x + INSET_MM, r.top() - INSET_MM), input.text.caption, l, tl, Some(LABEL_ACI), Some(r.w - 2.0 * INSET_MM));
                }
                let top_gap = caption_room(input, label.as_deref());
                let v = ecad_electrical::title_blocks::bind::shown(ecad_electrical::title_blocks::bind::value(input, bind), if_empty);
                if value_text(pen, input, (i, *r), origin, &v, draw, top_gap) {
                    drawn.cut.push(i);
                }
            }
            BlockItem::RevTable { at: r, rows, header, newest } => {
                // A laid out block has a number ([`TitleBlockLayout::fitted`]); any other draws one row.
                let rows = match rows {
                    RevRows::Count(n) => *n,
                    RevRows::Settings => 1,
                };
                rev_table(pen, input, *r, origin, rows, *header, *newest);
            }
            BlockItem::Logo { at: r, prims, .. } => match input.logos.get(&i) {
                Some(image) => pen.picture(image, *r, origin),
                None => logo(pen, input, *r, origin, prims),
            },
        }
    }
    drawn
}

/// The value or static text of item `i` in its box below `top_gap` mm, aligned, on more lines where the input has it folded; returns whether
/// it was cut.
fn value_text(pen: &mut Pen, input: &FrameInput, (i, r): (usize, Rect), origin: (f64, f64), value: &str, draw: &ItemDraw, top_gap: f64) -> bool {
    let tl = text_draw(input, draw);
    let room = r.w - 2.0 * INSET_MM;
    let y = origin.1 + r.y + (r.h - top_gap).max(0.0) / 2.0;
    let (x, h) = match draw.align {
        Align::Left => (r.x + INSET_MM, HAlign::Left),
        Align::Centre => (r.x + r.w / 2.0, HAlign::Center),
        Align::Right => (r.right() - INSET_MM, HAlign::Right),
    };
    // The ink as the canvas's colour index; plain ink takes the pen's.
    let aci = match draw.colour {
        Ink::Ink => None,
        Ink::Red => Some(RED_ACI),
    };
    if let Some(f) = input.folded.get(&i).filter(|f| f.value == value.trim()) {
        let tl = TextDraw { mm: f.mm, ..tl };
        for (up, line) in f.placed() {
            pen.letters((origin.0 + x, y + up), tl, line.to_string(), f.squeeze, (h, VAlign::Middle), aci);
        }
        return f.cut;
    }
    pen.text((origin.0 + x, y), tl, value, (h, VAlign::Middle), aci, Some(room))
}

/// A revision table: columns from the project's revision columns, a header row,
/// `rows` rows of the newest issued revisions.
fn rev_table(pen: &mut Pen, input: &FrameInput, r: Rect, origin: (f64, f64), rows: u8, header: bool, newest: Newest) {
    let (ox, oy) = (origin.0 + r.x, origin.1 + r.y);
    let thin = input.block.inner;
    let n = usize::from(rows) + usize::from(header);
    if n == 0 {
        return;
    }
    let rh = r.h / n as f64;
    let (widths, _) = ecad_electrical::releases::revisions::widths(&input.rev_columns, r.w);
    let mut xs = vec![0.0];
    for w in &widths {
        let last = xs.last().copied().unwrap_or(0.0);
        xs.push(last + w);
    }
    pen.rect((ox, oy), (ox + r.w, oy + r.h), thin, None);
    for x in xs.iter().skip(1).take(widths.len().saturating_sub(1)) {
        pen.line((ox + x, oy), (ox + x, oy + r.h), thin, None);
    }
    for i in 1..n {
        let y = oy + r.h - rh * i as f64;
        pen.line((ox, y), (ox + r.w, y), thin, None);
    }
    let tl = (HAlign::Left, VAlign::Top);
    if header {
        for (i, c) in input.rev_columns.iter().enumerate() {
            let x = xs.get(i).copied().unwrap_or_default();
            let w = widths.get(i).copied().unwrap_or_default();
            pen.text((ox + x + INSET_MM, oy + r.h - INSET_MM), input.text.caption, &c.header, tl, Some(LABEL_ACI), Some(w - 2.0 * INSET_MM));
        }
    }
    let mut draw = input.text.value;
    draw.mm = draw.mm.min(rh * ROW_FILL);
    let shown = input.revisions.len().min(usize::from(rows));
    for (k, rev) in input.revisions.iter().take(shown).enumerate() {
        // Row index from the top among the data rows.
        let row = match newest {
            Newest::Top => k,
            Newest::Bottom => usize::from(rows) - 1 - k,
        };
        let y = oy + r.h - rh * (row + usize::from(header)) as f64 - rh / 2.0;
        for (i, value) in rev.iter().enumerate() {
            let (x0, x1) = (xs.get(i).copied().unwrap_or_default(), xs.get(i + 1).copied().unwrap_or_default());
            pen.text((ox + x0 + INSET_MM, y), draw, value, (HAlign::Left, VAlign::Middle), None, Some(x1 - x0 - 2.0 * INSET_MM));
        }
    }
}

/// A logo fitted into its box keeping its proportions, centred.
fn logo(pen: &mut Pen, input: &FrameInput, r: Rect, origin: (f64, f64), prims: &[Primitive]) {
    let Some((lo, hi)) = ecad_model::geometry::geom::extents(prims) else { return };
    let (w, h) = (hi.x - lo.x, hi.y - lo.y);
    let s = match (w > 1e-9, h > 1e-9) {
        (true, true) => (r.w / w).min(r.h / h),
        (true, false) => r.w / w,
        (false, true) => r.h / h,
        (false, false) => 1.0,
    };
    if !s.is_finite() {
        return;
    }
    let to = Pt::new(origin.0 + pen.dx + r.x + (r.w - w * s) / 2.0, origin.1 + r.y + (r.h - h * s) / 2.0);
    for p in prims {
        let q = ecad_model::geometry::geom::place(p, lo, s, to, pen.k);
        pen.prim(&q, input.block.inner);
    }
}
